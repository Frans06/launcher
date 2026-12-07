//! Places, the Services they offer and the Restrictions they serve.
//!
//! A Place serves only the Restrictions marked on it. Anything unmarked, including a
//! Restriction added after the Place, counts as not served.

use std::collections::BTreeSet;

/// Identifies a Restriction on the shared list.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RestrictionId(String);

impl RestrictionId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Identifies a Place.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaceId(String);

impl PlaceId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How a Place can feed the team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Service {
    DineIn,
    Takeaway,
    Delivery,
}

/// A dietary rule on the team's shared list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restriction {
    id: RestrictionId,
    name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestrictionError {
    BlankName,
}

impl Restriction {
    /// A Restriction with `name` trimmed. A blank name is refused.
    pub fn new(id: RestrictionId, name: &str) -> Result<Self, RestrictionError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(RestrictionError::BlankName);
        }
        Ok(Self {
            id,
            name: name.to_owned(),
        })
    }

    pub fn id(&self) -> &RestrictionId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A point on the map, in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
    lat: f64,
    lng: f64,
}

/// [`Location::new`] refuses NaN, so every `Location` compares equal to itself.
impl Eq for Location {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationError {
    OutOfRange,
}

impl Location {
    /// A Location with `lat` from -90 to 90 and `lng` from -180 to 180, both inclusive.
    /// Any other value, NaN included, is refused.
    pub fn new(lat: f64, lng: f64) -> Result<Self, LocationError> {
        if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lng) {
            Ok(Self { lat, lng })
        } else {
            Err(LocationError::OutOfRange)
        }
    }

    pub fn lat(self) -> f64 {
        self.lat
    }

    pub fn lng(self) -> f64 {
        self.lng
    }
}

/// Somewhere the team can get lunch from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    id: PlaceId,
    name: String,
    walk_minutes: u32,
    services: BTreeSet<Service>,
    served: BTreeSet<RestrictionId>,
    location: Option<Location>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceError {
    BlankName,
    NoService,
    WalkTimeTooLong,
}

impl Place {
    /// Longest one-way Walk time a Place may have, in minutes.
    pub const MAX_WALK_MINUTES: u32 = 120;

    /// A Place with `name` trimmed. It needs a name, at least one Service and a Walk time
    /// of at most [`Self::MAX_WALK_MINUTES`].
    pub fn new(
        id: PlaceId,
        name: &str,
        walk_minutes: u32,
        services: BTreeSet<Service>,
        served: BTreeSet<RestrictionId>,
    ) -> Result<Self, PlaceError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(PlaceError::BlankName);
        }
        if services.is_empty() {
            return Err(PlaceError::NoService);
        }
        if walk_minutes > Self::MAX_WALK_MINUTES {
            return Err(PlaceError::WalkTimeTooLong);
        }
        Ok(Self {
            id,
            name: name.to_owned(),
            walk_minutes,
            services,
            served,
            location: None,
        })
    }

    /// This Place at `location`; `None` means nobody set where it is.
    pub fn with_location(self, location: Option<Location>) -> Self {
        Self { location, ..self }
    }

    /// Where the Place is, if anybody set it. The ballot ignores it.
    pub fn location(&self) -> Option<Location> {
        self.location
    }

    pub fn id(&self) -> &PlaceId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// One-way walking minutes from the office.
    pub fn walk_minutes(&self) -> u32 {
        self.walk_minutes
    }

    pub fn services(&self) -> &BTreeSet<Service> {
        &self.services
    }

    pub fn offers(&self, service: Service) -> bool {
        self.services.contains(&service)
    }

    /// The Restrictions marked as served.
    pub fn served(&self) -> &BTreeSet<RestrictionId> {
        &self.served
    }

    /// Whether `restriction` is marked as served. Unmarked means not served.
    pub fn serves(&self, restriction: &RestrictionId) -> bool {
        self.served.contains(restriction)
    }

    /// Whether every one of `restrictions` is served. True for none.
    pub fn serves_all<'a>(
        &self,
        restrictions: impl IntoIterator<Item = &'a RestrictionId>,
    ) -> bool {
        restrictions
            .into_iter()
            .all(|restriction| self.serves(restriction))
    }
}
