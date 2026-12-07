//! Routes for a day's Lunch: read it, and send it commands.
//!
//! Every change goes through [`luncher_core::lunch::apply_command`]; production runs these
//! routes inside the day's Durable Object, so commands for one day run one at a time.

use luncher_api as api;
use luncher_api::ErrorCode;
use luncher_core::Timestamp;
use std::collections::{BTreeMap, BTreeSet};

use luncher_core::ballot::Visit;
use luncher_core::ballot::{self, Ballot, CandidateSource, Settings};
use luncher_core::lunch::{
    self, Command, DomainError, Format, Lunch, LunchDate, LunchResult, LunchStatus,
};
use luncher_core::nominations::Nomination;
use luncher_core::places::{PlaceId, RestrictionId};
use luncher_core::voting;

use crate::application::{Application, Request, Response, error, json, parse_body};
use crate::places_routes::{bad_request, place_to_wire, store};
use crate::ports::{
    Account, AccountStore, Clock, IdGen, LunchStore, Notifier, PasswordHasher, PlaceStore,
    SignInLimiter, StoreError,
};

impl<C, I, A, P, S, L, N, R> Application<C, I, A, P, S, L, N, R>
where
    C: Clock,
    I: IdGen,
    A: AccountStore,
    P: PasswordHasher,
    S: PlaceStore,
    L: LunchStore,
    N: Notifier,
    R: SignInLimiter,
{
    /// `GET /v1/lunches/{date}` when `member` is `None`, otherwise
    /// `POST /v1/lunches/{date}/commands` sent by `member`.
    pub(crate) async fn lunch_route(
        &self,
        request: &Request,
        date: &str,
        member: Option<&Account>,
    ) -> Response {
        let result = match (LunchDate::parse(date), member) {
            (None, _) => Err(bad_request("the date must be a real day as YYYY-MM-DD")),
            (Some(date), None) => self.read_lunch(&date).await,
            (Some(date), Some(member)) => self.run_command(request, date, member).await,
        };
        result.unwrap_or_else(|response| response)
    }

    /// `GET /v1/lunches/{date}/ballot[?max_walk_minutes=N]` asked by `member`.
    pub(crate) async fn ballot_route(
        &self,
        request: &Request,
        date: &str,
        member: &Account,
    ) -> Response {
        self.ballot(request, date, member)
            .await
            .unwrap_or_else(|response| response)
    }

    async fn ballot(
        &self,
        request: &Request,
        date: &str,
        member: &Account,
    ) -> Result<Response, Response> {
        let date = LunchDate::parse(date)
            .ok_or_else(|| bad_request("the date must be a real day as YYYY-MM-DD"))?;
        let max_walk_minutes = max_walk_minutes(request.query.as_deref())?;
        let lunch = self
            .ports
            .lunches
            .find_lunch(&date)
            .await
            .map_err(store)?
            .ok_or_else(|| error(404, ErrorCode::NotFound, "Nobody started this Lunch yet."))?;
        if lunch.status() == LunchStatus::Closed {
            return Err(refusal(DomainError::Closed));
        }
        let full = self.full_ballot(&lunch).await.map_err(store)?.ballot;
        let counts: BTreeMap<PlaceId, u32> =
            voting::approval_counts(&lunch, &full).into_iter().collect();
        let shown = match max_walk_minutes {
            Some(max) => ballot::filter_by_walk_time(&full, max),
            None => full,
        };
        let mut response = self.ballot_to_wire(&shown, &counts).await?;
        response.my_approved_place_ids = lunch
            .vote_of(&member.id)
            .map(|vote| {
                vote.approved()
                    .iter()
                    .map(|id| id.as_str().to_owned())
                    .collect()
            })
            .unwrap_or_default();
        Ok(json(200, &response))
    }

    /// The Ballot of `lunch` as it stands, before any Walk time filter, with the open
    /// Nominations and Visits it was built from.
    async fn full_ballot(&self, lunch: &Lunch) -> Result<FullBallot, StoreError> {
        let mut restrictions: BTreeMap<String, BTreeSet<RestrictionId>> = BTreeMap::new();
        for attendee in lunch.attendees() {
            let chosen = self
                .ports
                .places
                .member_restrictions(attendee.member_id())
                .await?;
            restrictions.insert(
                attendee.member_id().to_owned(),
                chosen.into_iter().collect(),
            );
        }
        let places = self.ports.places.list_places().await?;
        let open_nominations = self.ports.places.list_open_nominations().await?;
        let visits = self.ports.lunches.list_visits().await?;
        let settings = self.ports.lunches.settings().await?;
        let ballot = ballot::build_ballot(
            lunch,
            &restrictions,
            &places,
            &open_nominations,
            &visits,
            &settings,
        );
        Ok(FullBallot {
            ballot,
            open_nominations,
            visits,
        })
    }

    /// Closes voting on the Lunch of `date`: tallies its Ballot, stores the result, sets
    /// the winner's open Nominations to won, records the Visit and sends a `Result` event.
    /// Does nothing when the day has no Lunch or voting already closed. Production calls
    /// this from the Lunch Durable Object's alarm.
    pub async fn close_voting(&self, date: &LunchDate) -> Result<(), StoreError> {
        let Some(lunch) = self.ports.lunches.find_lunch(date).await? else {
            return Ok(());
        };
        if lunch.status() == LunchStatus::Closed {
            return Ok(());
        }
        let full = self.full_ballot(&lunch).await?;
        let result = voting::tally(&lunch, &full.ballot, &full.visits);
        let won = voting::nominations_to_close(&result, &full.open_nominations);
        let visit = match &result {
            LunchResult::Winner(place_id) => Some(Visit::new(place_id.clone(), date.clone())),
            LunchResult::NoWinner => None,
        };
        let command = Command::CloseVoting { result };
        let closed = lunch::apply_command(Some(&lunch), command, self.ports.clock.now())
            .expect("an open Lunch always closes");
        self.ports
            .lunches
            .record_result(&closed, &won, visit.as_ref())
            .await?;
        let lunch = self.lunch_to_wire_or_store_error(&closed).await?;
        self.ports
            .notifier
            .notify(&api::LunchEvent::Result { lunch })
            .await;
        Ok(())
    }

    /// When voting on the Lunch of `date` closes, or `None` when the day has no Lunch or
    /// voting already closed. The Lunch Durable Object sets its alarm to this time.
    pub async fn voting_closes_at(
        &self,
        date: &LunchDate,
    ) -> Result<Option<Timestamp>, StoreError> {
        let Some(lunch) = self.ports.lunches.find_lunch(date).await? else {
            return Ok(None);
        };
        if lunch.status() == LunchStatus::Closed {
            return Ok(None);
        }
        let settings = self.ports.lunches.settings().await?;
        Ok(Some(voting::voting_closes_at(
            lunch.departure_time(),
            &settings,
        )))
    }

    /// `ballot` on the wire, each Candidate with its count from `counts`. Leaves
    /// `my_approved_place_ids` empty.
    async fn ballot_to_wire(
        &self,
        ballot: &Ballot,
        counts: &BTreeMap<PlaceId, u32>,
    ) -> Result<api::BallotResponse, Response> {
        let accounts = self.ports.accounts.list_accounts().await.map_err(store)?;
        let candidates = ballot
            .candidates()
            .iter()
            .map(|candidate| api::Candidate {
                place: place_to_wire(candidate.place()),
                source: match candidate.source() {
                    CandidateSource::Nomination => api::CandidateSource::Nomination,
                    CandidateSource::RecentWinner => api::CandidateSource::RecentWinner,
                },
                flagged_for: candidate
                    .flagged_for()
                    .iter()
                    .map(|member_id| api::FlaggedAttendee {
                        member_id: member_id.clone(),
                        name: accounts
                            .iter()
                            .find(|account| &account.id == member_id)
                            .map_or(member_id.as_str(), |account| account.name.as_str())
                            .to_owned(),
                    })
                    .collect(),
                approvals: counts.get(candidate.place().id()).copied().unwrap_or(0),
            })
            .collect();
        Ok(api::BallotResponse {
            candidates,
            my_approved_place_ids: Vec::new(),
        })
    }

    async fn read_lunch(&self, date: &LunchDate) -> Result<Response, Response> {
        let lunch = self.ports.lunches.find_lunch(date).await.map_err(store)?;
        let lunch = match lunch {
            Some(lunch) => Some(self.lunch_to_wire(&lunch).await?),
            None => None,
        };
        Ok(json(200, &api::LunchResponse { lunch }))
    }

    async fn run_command(
        &self,
        request: &Request,
        date: LunchDate,
        member: &Account,
    ) -> Result<Response, Response> {
        let body: api::LunchCommand = parse_body(request)?;
        let current = self.ports.lunches.find_lunch(&date).await.map_err(store)?;
        let settings = self.ports.lunches.settings().await.map_err(store)?;
        let command = command_from_wire(body, date, member, &settings);
        let starting = matches!(command, Command::StartLunch { .. });
        let now = self.ports.clock.now();
        let next =
            lunch::apply_command(current.as_ref(), command, now).map_err(
                |refused| match refused {
                    DomainError::DepartureTooSoon => departure_too_soon(&settings),
                    refused => refusal(refused),
                },
            )?;
        if current.as_ref() == Some(&next) {
            let lunch = self.lunch_to_wire(&next).await?;
            return Ok(json(200, &api::LunchResponse { lunch: Some(lunch) }));
        }
        if current.is_none() {
            if !self
                .ports
                .lunches
                .insert_lunch(&next)
                .await
                .map_err(store)?
            {
                return Err(refusal(DomainError::AlreadyStarted));
            }
        } else {
            self.ports
                .lunches
                .update_lunch(&next)
                .await
                .map_err(store)?;
        }
        let lunch = self.lunch_to_wire(&next).await?;
        let event = if starting {
            api::LunchEvent::LunchStarted {
                lunch: lunch.clone(),
            }
        } else {
            api::LunchEvent::LunchChanged {
                lunch: lunch.clone(),
            }
        };
        self.ports.notifier.notify(&event).await;
        Ok(json(200, &api::LunchResponse { lunch: Some(lunch) }))
    }

    /// `lunch` with member names. An account that is gone shows its id as the name.
    async fn lunch_to_wire(&self, lunch: &Lunch) -> Result<api::Lunch, Response> {
        self.lunch_to_wire_or_store_error(lunch)
            .await
            .map_err(store)
    }

    async fn lunch_to_wire_or_store_error(&self, lunch: &Lunch) -> Result<api::Lunch, StoreError> {
        let accounts = self.ports.accounts.list_accounts().await?;
        let settings = self.ports.lunches.settings().await?;
        let winner = match lunch.result() {
            Some(LunchResult::Winner(place_id)) => self
                .ports
                .places
                .list_places()
                .await?
                .iter()
                .find(|place| place.id() == place_id)
                .map(place_to_wire),
            _ => None,
        };
        let name = |member_id: &str| {
            accounts
                .iter()
                .find(|account| account.id == member_id)
                .map_or(member_id, |account| account.name.as_str())
                .to_owned()
        };
        Ok(api::Lunch {
            date: lunch.date().as_str().to_owned(),
            format: format_to_wire(lunch.format()),
            departure_time_ms: lunch.departure_time().unix_millis(),
            voting_closes_at_ms: voting::voting_closes_at(lunch.departure_time(), &settings)
                .unix_millis(),
            started_by_id: lunch.started_by().to_owned(),
            started_by_name: name(lunch.started_by()),
            format_locked: lunch.format_locked(),
            status: match lunch.status() {
                LunchStatus::Open => api::LunchStatus::Open,
                LunchStatus::Closed => api::LunchStatus::Closed,
            },
            winner,
            attendees: lunch
                .attendees()
                .iter()
                .map(|attendee| api::Attendee {
                    member_id: attendee.member_id().to_owned(),
                    name: name(attendee.member_id()),
                    time_limit_ms: attendee.time_limit().map(Timestamp::unix_millis),
                })
                .collect(),
        })
    }
}

/// The `max_walk_minutes` of `query`, `None` when absent, or a 400 when it is not a whole
/// number of minutes.
fn max_walk_minutes(query: Option<&str>) -> Result<Option<u32>, Response> {
    let Some(value) = query
        .into_iter()
        .flat_map(|query| query.split('&'))
        .find_map(|pair| pair.strip_prefix("max_walk_minutes="))
    else {
        return Ok(None);
    };
    value
        .parse()
        .map(Some)
        .map_err(|_| bad_request("max_walk_minutes must be a whole number of minutes"))
}

fn command_from_wire(
    command: api::LunchCommand,
    date: LunchDate,
    member: &Account,
    settings: &Settings,
) -> Command {
    match command {
        api::LunchCommand::StartLunch {
            format,
            departure_time_ms,
        } => {
            let departure_time = Timestamp::from_unix_millis(departure_time_ms);
            Command::StartLunch {
                date,
                format: format_from_wire(format),
                departure_time,
                voting_closes_at: voting::voting_closes_at(departure_time, settings),
                started_by: member.id.clone(),
            }
        }
        api::LunchCommand::SetFormat { format } => Command::SetFormat {
            format: format_from_wire(format),
        },
        api::LunchCommand::Join => Command::Join {
            member_id: member.id.clone(),
        },
        api::LunchCommand::SetTimeLimit { time_limit_ms } => Command::SetTimeLimit {
            member_id: member.id.clone(),
            time_limit: time_limit_ms.map(Timestamp::from_unix_millis),
        },
        api::LunchCommand::CastVote { approved_place_ids } => Command::CastVote {
            member_id: member.id.clone(),
            approved_place_ids: approved_place_ids.into_iter().map(PlaceId::new).collect(),
        },
    }
}

fn departure_too_soon(settings: &Settings) -> Response {
    bad_request(&format!(
        "Voting would already be closed. Choose a Departure time more than {} minutes away.",
        settings.voting_close_lead_minutes
    ))
}

fn refusal(refused: DomainError) -> Response {
    match refused {
        DomainError::AlreadyStarted => error(
            409,
            ErrorCode::Conflict,
            "Someone already started today's Lunch.",
        ),
        DomainError::NoLunch => error(404, ErrorCode::NotFound, "Nobody started this Lunch yet."),
        DomainError::DepartureTooSoon => {
            bad_request("Voting would already be closed. Choose a later Departure time.")
        }
        DomainError::FormatLocked => error(
            409,
            ErrorCode::Conflict,
            "The Format is locked: someone already voted.",
        ),
        DomainError::Closed => error(409, ErrorCode::Conflict, "Voting for this Lunch closed."),
        DomainError::NotAttendee => error(403, ErrorCode::Forbidden, "Join the Lunch first."),
        DomainError::TimeLimitNotAfterDeparture => {
            bad_request("The Time limit must be after the Departure time.")
        }
    }
}

pub(crate) fn format_from_wire(format: api::Format) -> Format {
    match format {
        api::Format::EatOut => Format::EatOut,
        api::Format::OrderIn => Format::OrderIn,
    }
}

pub(crate) fn format_to_wire(format: Format) -> api::Format {
    match format {
        Format::EatOut => api::Format::EatOut,
        Format::OrderIn => api::Format::OrderIn,
    }
}

struct FullBallot {
    ballot: Ballot,
    open_nominations: Vec<Nomination>,
    visits: Vec<Visit>,
}
