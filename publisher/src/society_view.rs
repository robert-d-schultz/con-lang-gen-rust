//! How a people lived, in words: from the record's `Society`.

use conlang_engine::world::{Descent, Polity, Pursuit, Settlement, Society, Subsistence};
use serde::Serialize;

/// How a people lived, for a row of a table and for sentences about "them".
#[derive(Debug, Serialize)]
pub struct SocietyView {
    /// Who they were, as "semi-nomadic herders".
    pub who: String,
    /// What fed them: "mixed farming".
    pub subsistence: &'static str,
    /// Where they dwelt: "scattered homesteads".
    pub settlement: &'static str,
    /// The units in which they decided their affairs: "chiefdoms".
    pub polity: &'static str,
    /// The same, after "they": "were ruled by chiefs".
    pub governed: &'static str,
    /// The line in which they reckoned descent: "patrilineal".
    pub descent: &'static str,
    /// What a few of them did besides, if anything: "weaving".
    pub pursuit: Option<&'static str>,
    /// The same, after "some of them": "wove cloth for trade".
    pub pursued: Option<&'static str>,
}

impl SocietyView {
    #[must_use]
    pub fn of(s: Society) -> Self {
        let (polity, governed) = ruled(s.polity);
        let pursuit = s.pursuit.map(pursuit);
        Self {
            who: way_of_life(s),
            subsistence: match s.subsistence {
                Subsistence::Foraging => "hunting and gathering",
                Subsistence::Herding => "herding",
                Subsistence::ShiftingFields => "shifting cultivation",
                Subsistence::MixedFarming => "mixed farming",
                Subsistence::IntensiveFarming => "intensive farming",
            },
            settlement: match s.settlement {
                Settlement::Camps => "camps",
                Settlement::Seasonal => "seasonal villages",
                Settlement::Homesteads => "scattered homesteads",
                Settlement::Villages => "villages",
                Settlement::Towns => "villages and towns",
            },
            polity,
            governed,
            descent: match s.descent {
                Descent::Patrilineal => "patrilineal",
                Descent::Matrilineal => "matrilineal",
                Descent::Bilateral => "bilateral",
            },
            pursuit: pursuit.map(|p| p.0),
            pursued: pursuit.map(|p| p.1),
        }
    }
}

const fn ruled(p: Polity) -> (&'static str, &'static str) {
    match p {
        Polity::Bands => ("bands", "had no leaders beyond those of each band"),
        Polity::Villages => (
            "self-governing villages",
            "had no authority above the village",
        ),
        Polity::Clans => ("clans", "were divided into clans without a common ruler"),
        Polity::Confederacy => ("confederacy", "were joined in a confederacy of tribes"),
        Polity::Chiefdoms => ("chiefdoms", "were ruled by a number of chiefs"),
        Polity::CityStates => ("city-states", "were divided among city-states"),
        Polity::Kingdom => ("kingdom", "were ruled by a king"),
    }
}

const fn pursuit(p: Pursuit) -> (&'static str, &'static str) {
    match p {
        Pursuit::Fishing => ("fishing", "lived by fishing"),
        Pursuit::Seafaring => ("seafaring", "were sailors and traded overseas"),
        Pursuit::Caravans => ("caravan trade", "led caravans"),
        Pursuit::Metalwork => ("metalwork", "mined and worked metal"),
        Pursuit::Salt => ("salt making", "made salt for trade"),
        Pursuit::Weaving => ("weaving", "wove cloth for trade"),
        Pursuit::HorseBreeding => ("horse breeding", "bred horses"),
        Pursuit::Woodworking => ("woodworking", "felled and worked timber"),
        Pursuit::Beekeeping => ("beekeeping", "kept bees"),
    }
}

/// Who a people was, in a word: "herders".
#[must_use]
pub const fn livelihood(s: Subsistence) -> &'static str {
    match s {
        Subsistence::Foraging => "hunter-gatherers",
        Subsistence::Herding => "herders",
        Subsistence::ShiftingFields | Subsistence::MixedFarming | Subsistence::IntensiveFarming => {
            "farmers"
        }
    }
}

/// The same with more about it: "semi-nomadic herders".
#[must_use]
pub fn way_of_life(s: Society) -> String {
    let who = livelihood(s.subsistence);
    match (s.subsistence, s.settlement) {
        (Subsistence::ShiftingFields, _) => "shifting cultivators".to_owned(),
        (Subsistence::Herding, Settlement::Camps) => format!("nomadic {who}"),
        (_, Settlement::Seasonal) => format!("semi-nomadic {who}"),
        _ => who.to_owned(),
    }
}
