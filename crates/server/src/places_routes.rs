//! Routes for the shared Restriction list, members' own Restrictions, Places and Nominations.

use std::collections::BTreeSet;

use luncher_api as api;
use luncher_api::ErrorCode;
use luncher_core::nominations::{Nomination, NominationError, NominationId};
use luncher_core::places::{Location, Place, PlaceId, Restriction, RestrictionId, Service};

use crate::application::{
    Application, Method, Request, Response, error, internal_error, json, no_content,
    not_found_empty, parse_body,
};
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
    /// Answers an authenticated request to `/v1/restrictions`, `/v1/members/{id}/restrictions`,
    /// `/v1/nominations`, `/v1/nominations/{id}`,
    /// `/v1/places` or `/v1/places/{id}`. `segments` is the path split on `/`.
    pub(crate) async fn places_route(
        &self,
        request: &Request,
        segments: &[&str],
        account: &Account,
    ) -> Response {
        let result = match (request.method, segments) {
            (Method::Get, ["v1", "restrictions"]) => self.list_restrictions().await,
            (Method::Post, ["v1", "restrictions"]) => self.add_restriction(request).await,
            (Method::Get, ["v1", "members", member_id, "restrictions"]) => {
                self.member_restrictions(account, member_id).await
            }
            (Method::Put, ["v1", "members", member_id, "restrictions"]) => {
                self.set_member_restrictions(request, account, member_id)
                    .await
            }
            (Method::Get, ["v1", "places"]) => self.list_places().await,
            (Method::Post, ["v1", "places"]) => self.add_place(request).await,
            (Method::Put, ["v1", "places", place_id]) => self.edit_place(request, place_id).await,
            (Method::Get, ["v1", "nominations"]) => self.list_nominations().await,
            (Method::Post, ["v1", "nominations"]) => self.nominate(request, account).await,
            (Method::Delete, ["v1", "nominations", nomination_id]) => {
                self.withdraw_nomination(account, nomination_id).await
            }
            _ => return not_found_empty(),
        };
        result.unwrap_or_else(|response| response)
    }

    async fn list_restrictions(&self) -> Result<Response, Response> {
        let mut restrictions = self.ports.places.list_restrictions().await.map_err(store)?;
        restrictions.sort_by_key(|restriction| restriction.name().to_lowercase());
        let body: Vec<api::Restriction> = restrictions.iter().map(restriction_to_wire).collect();
        Ok(json(200, &body))
    }

    async fn add_restriction(&self, request: &Request) -> Result<Response, Response> {
        let body: api::CreateRestrictionRequest = parse_body(request)?;
        let id = RestrictionId::new(self.ports.ids.new_id());
        let restriction = Restriction::new(id, &body.name)
            .map_err(|_| bad_request("a Restriction needs a name"))?;
        if !self
            .ports
            .places
            .add_restriction(&restriction)
            .await
            .map_err(store)?
        {
            return Err(error(
                409,
                ErrorCode::Conflict,
                "A Restriction with this name already exists.",
            ));
        }
        Ok(json(201, &restriction_to_wire(&restriction)))
    }

    async fn member_restrictions(
        &self,
        account: &Account,
        member_id: &str,
    ) -> Result<Response, Response> {
        own_member(account, member_id)?;
        let ids = self
            .ports
            .places
            .member_restrictions(member_id)
            .await
            .map_err(store)?;
        Ok(json(200, &member_restrictions_to_wire(ids)))
    }

    async fn set_member_restrictions(
        &self,
        request: &Request,
        account: &Account,
        member_id: &str,
    ) -> Result<Response, Response> {
        own_member(account, member_id)?;
        let body: api::MemberRestrictions = parse_body(request)?;
        let chosen: BTreeSet<RestrictionId> = body
            .restriction_ids
            .into_iter()
            .map(RestrictionId::new)
            .collect();
        self.require_known_restrictions(&chosen).await?;
        let chosen: Vec<RestrictionId> = chosen.into_iter().collect();
        self.ports
            .places
            .set_member_restrictions(member_id, &chosen)
            .await
            .map_err(store)?;
        Ok(json(200, &member_restrictions_to_wire(chosen)))
    }

    async fn list_places(&self) -> Result<Response, Response> {
        let mut places = self.ports.places.list_places().await.map_err(store)?;
        places.sort_by_key(|place| place.name().to_lowercase());
        let body: Vec<api::Place> = places.iter().map(place_to_wire).collect();
        Ok(json(200, &body))
    }

    async fn add_place(&self, request: &Request) -> Result<Response, Response> {
        let input: api::PlaceInput = parse_body(request)?;
        let id = PlaceId::new(self.ports.ids.new_id());
        let place = self.place_from_input(id, input).await?;
        self.ports.places.save_place(&place).await.map_err(store)?;
        Ok(json(201, &place_to_wire(&place)))
    }

    async fn edit_place(&self, request: &Request, place_id: &str) -> Result<Response, Response> {
        let id = PlaceId::new(place_id);
        if self
            .ports
            .places
            .find_place(&id)
            .await
            .map_err(store)?
            .is_none()
        {
            return Err(error(
                404,
                ErrorCode::NotFound,
                "There is no Place with this id.",
            ));
        }
        let input: api::PlaceInput = parse_body(request)?;
        let place = self.place_from_input(id, input).await?;
        self.ports.places.save_place(&place).await.map_err(store)?;
        Ok(json(200, &place_to_wire(&place)))
    }

    /// The Place `input` describes, or a 400 when it breaks a Place rule or marks a
    /// Restriction that is not on the shared list.
    async fn place_from_input(
        &self,
        id: PlaceId,
        input: api::PlaceInput,
    ) -> Result<Place, Response> {
        let served: BTreeSet<RestrictionId> = input
            .served_restriction_ids
            .into_iter()
            .map(RestrictionId::new)
            .collect();
        self.require_known_restrictions(&served).await?;
        let location = input.location.map(location_from_wire).transpose()?;
        let services = input.services.into_iter().map(service_from_wire).collect();
        let place =
            Place::new(id, &input.name, input.walk_minutes, services, served).map_err(|_| {
                bad_request(
                    "a Place needs a name, a Service and a Walk time of at most 120 minutes",
                )
            })?;
        Ok(place.with_location(location))
    }

    async fn list_nominations(&self) -> Result<Response, Response> {
        let nominations = self
            .ports
            .places
            .list_open_nominations()
            .await
            .map_err(store)?;
        let mut body = self.nominations_to_wire(&nominations).await?;
        body.sort_by_key(|nomination| {
            (
                nomination.place_name.to_lowercase(),
                nomination.nominator_name.to_lowercase(),
            )
        });
        Ok(json(200, &body))
    }

    async fn nominate(&self, request: &Request, account: &Account) -> Result<Response, Response> {
        let body: api::CreateNominationRequest = parse_body(request)?;
        let place_id = PlaceId::new(body.place_id);
        if self
            .ports
            .places
            .find_place(&place_id)
            .await
            .map_err(store)?
            .is_none()
        {
            return Err(bad_request("there is no Place with this id"));
        }
        let id = NominationId::new(self.ports.ids.new_id());
        let nomination = Nomination::open(id, place_id, account.id.clone());
        if !self
            .ports
            .places
            .add_nomination(&nomination)
            .await
            .map_err(store)?
        {
            return Err(error(
                409,
                ErrorCode::Conflict,
                "You already nominated this Place.",
            ));
        }
        let mut body = self.nominations_to_wire(&[nomination]).await?;
        Ok(json(201, &body.remove(0)))
    }

    async fn withdraw_nomination(
        &self,
        account: &Account,
        nomination_id: &str,
    ) -> Result<Response, Response> {
        let not_found = || {
            error(
                404,
                ErrorCode::NotFound,
                "There is no open Nomination with this id.",
            )
        };
        let nomination = self
            .ports
            .places
            .find_nomination(&NominationId::new(nomination_id))
            .await
            .map_err(store)?
            .ok_or_else(not_found)?;
        let withdrawn = nomination
            .withdraw(&account.id)
            .map_err(|refusal| match refusal {
                NominationError::NotNominator => error(
                    403,
                    ErrorCode::Forbidden,
                    "You can withdraw only your own Nominations.",
                ),
                NominationError::NotOpen => not_found(),
            })?;
        self.ports
            .places
            .save_nomination(&withdrawn)
            .await
            .map_err(store)?;
        Ok(no_content())
    }

    /// `nominations` with their Place and nominator names. A Place or account that is gone
    /// shows its id as the name.
    async fn nominations_to_wire(
        &self,
        nominations: &[Nomination],
    ) -> Result<Vec<api::Nomination>, Response> {
        let places = self.ports.places.list_places().await.map_err(store)?;
        let accounts = self.ports.accounts.list_accounts().await.map_err(store)?;
        Ok(nominations
            .iter()
            .map(|nomination| {
                let place_name = places
                    .iter()
                    .find(|place| place.id() == nomination.place_id())
                    .map_or(nomination.place_id().as_str(), Place::name);
                let nominator_name = accounts
                    .iter()
                    .find(|account| account.id == nomination.nominator_id())
                    .map_or(nomination.nominator_id(), |account| account.name.as_str());
                api::Nomination {
                    id: nomination.id().as_str().to_owned(),
                    place_id: nomination.place_id().as_str().to_owned(),
                    place_name: place_name.to_owned(),
                    nominator_id: nomination.nominator_id().to_owned(),
                    nominator_name: nominator_name.to_owned(),
                }
            })
            .collect())
    }

    async fn require_known_restrictions(
        &self,
        ids: &BTreeSet<RestrictionId>,
    ) -> Result<(), Response> {
        if ids.is_empty() {
            return Ok(());
        }
        let known: BTreeSet<RestrictionId> = self
            .ports
            .places
            .list_restrictions()
            .await
            .map_err(store)?
            .into_iter()
            .map(|restriction| restriction.id().clone())
            .collect();
        if ids.is_subset(&known) {
            Ok(())
        } else {
            Err(bad_request("a Restriction id is not on the shared list"))
        }
    }
}

fn own_member(account: &Account, member_id: &str) -> Result<(), Response> {
    if account.id == member_id {
        Ok(())
    } else {
        Err(error(
            403,
            ErrorCode::Forbidden,
            "You can change only your own Restrictions.",
        ))
    }
}

pub(crate) fn store(_: StoreError) -> Response {
    internal_error()
}

pub(crate) fn bad_request(message: &str) -> Response {
    error(400, ErrorCode::BadRequest, message)
}

fn restriction_to_wire(restriction: &Restriction) -> api::Restriction {
    api::Restriction {
        id: restriction.id().as_str().to_owned(),
        name: restriction.name().to_owned(),
    }
}

fn member_restrictions_to_wire(
    ids: impl IntoIterator<Item = RestrictionId>,
) -> api::MemberRestrictions {
    let mut restriction_ids: Vec<String> =
        ids.into_iter().map(|id| id.as_str().to_owned()).collect();
    restriction_ids.sort();
    api::MemberRestrictions { restriction_ids }
}

pub(crate) fn place_to_wire(place: &Place) -> api::Place {
    api::Place {
        id: place.id().as_str().to_owned(),
        name: place.name().to_owned(),
        walk_minutes: place.walk_minutes(),
        services: place
            .services()
            .iter()
            .copied()
            .map(service_to_wire)
            .collect(),
        served_restriction_ids: place
            .served()
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect(),
        location: place.location().map(location_to_wire),
    }
}

/// The core Location of `location`, or a 400 when a coordinate is out of range.
pub(crate) fn location_from_wire(location: api::Location) -> Result<Location, Response> {
    Location::new(location.lat, location.lng).map_err(|_| {
        bad_request("a location needs a latitude from -90 to 90 and a longitude from -180 to 180")
    })
}

pub(crate) fn location_to_wire(location: Location) -> api::Location {
    api::Location {
        lat: location.lat(),
        lng: location.lng(),
    }
}

pub(crate) fn service_from_wire(service: api::Service) -> Service {
    match service {
        api::Service::DineIn => Service::DineIn,
        api::Service::Takeaway => Service::Takeaway,
        api::Service::Delivery => Service::Delivery,
    }
}

pub(crate) fn service_to_wire(service: Service) -> api::Service {
    match service {
        Service::DineIn => api::Service::DineIn,
        Service::Takeaway => api::Service::Takeaway,
        Service::Delivery => api::Service::Delivery,
    }
}
