//! The cities the world clock offers, each with the platform's name for its time zone, and
//! the search that finds them by name or country.

use crate::Language;

/// A city of the world clock. `zone` is the Windows time zone's key name; a world clock keeps
/// the city by its English name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct City {
    pub name_en: &'static str,
    pub country_en: &'static str,
    pub zone: &'static str,
}

impl City {
    pub const fn name(&self, _: Language) -> &'static str {
        self.name_en
    }

    pub const fn country(&self, _: Language) -> &'static str {
        self.country_en
    }
}

const fn city(
    name_en: &'static str,
    country_en: &'static str,
    zone: &'static str,
) -> City {
    City {
        name_en,
        country_en,
        zone,
    }
}

const BR: &str = "Brazil";
const US: &str = "United States";
const BRASILIA: &str = "E. South America Standard Time";
const EASTERN: &str = "Eastern Standard Time";
const CENTRAL: &str = "Central Standard Time";
const PACIFIC: &str = "Pacific Standard Time";
const W_EUROPE: &str = "W. Europe Standard Time";
const ROMANCE: &str = "Romance Standard Time";

/// Every city on offer.
pub const CITIES: &[City] = &[
    city("São Paulo", BR, BRASILIA),
    city("Rio de Janeiro", BR, BRASILIA),
    city("Brasília", BR, BRASILIA),
    city("Belo Horizonte", BR, BRASILIA),
    city("Curitiba", BR, BRASILIA),
    city("Porto Alegre", BR, BRASILIA),
    city("Florianópolis", BR, BRASILIA),
    city("Salvador", BR, "Bahia Standard Time"),
    city("Recife", BR, "SA Eastern Standard Time"),
    city("Fortaleza", BR, "SA Eastern Standard Time"),
    city("Belém", BR, "SA Eastern Standard Time"),
    city("Manaus", BR, "SA Western Standard Time"),
    city("Cuiabá", BR, "Central Brazilian Standard Time"),
    city("Rio Branco", BR, "SA Pacific Standard Time"),
    city("Fernando de Noronha", BR, "UTC-02"),
    city("Lisbon", "Portugal", "GMT Standard Time"),
    city("Porto", "Portugal", "GMT Standard Time"),
    city("New York", US, EASTERN),
    city("Washington, D.C.", US, EASTERN),
    city("Miami", US, EASTERN),
    city("Boston", US, EASTERN),
    city("Orlando", US, EASTERN),
    city("Chicago", US, CENTRAL),
    city("Houston", US, CENTRAL),
    city("Dallas", US, CENTRAL),
    city("Denver", US, "Mountain Standard Time"),
    city("Phoenix", US, "US Mountain Standard Time"),
    city("Los Angeles", US, PACIFIC),
    city("San Francisco", US, PACIFIC),
    city("Seattle", US, PACIFIC),
    city("Las Vegas", US, PACIFIC),
    city("Anchorage", US, "Alaskan Standard Time"),
    city("Honolulu", US, "Hawaiian Standard Time"),
    city("Toronto", "Canada", EASTERN),
    city("Montreal", "Canada", EASTERN),
    city("Vancouver", "Canada", PACIFIC),
    city("Halifax", "Canada", "Atlantic Standard Time"),
    city("St. John's", "Canada", "Newfoundland Standard Time"),
    city("Mexico City", "Mexico", "Central Standard Time (Mexico)"),
    city("Cancún", "Mexico", "Eastern Standard Time (Mexico)"),
    city("Tijuana", "Mexico", "Pacific Standard Time (Mexico)"),
    city("Havana", "Cuba", "Cuba Standard Time"),
    city("Guatemala City", "Guatemala", "Central America Standard Time"),
    city("San José", "Costa Rica", "Central America Standard Time"),
    city("Panama City", "Panama", "SA Pacific Standard Time"),
    city("San Juan", "Puerto Rico", "SA Western Standard Time"),
    city("Santo Domingo", "Dominican Republic", "SA Western Standard Time"),
    city("Bogotá", "Colombia", "SA Pacific Standard Time"),
    city("Lima", "Peru", "SA Pacific Standard Time"),
    city("Quito", "Ecuador", "SA Pacific Standard Time"),
    city("Caracas", "Venezuela", "Venezuela Standard Time"),
    city("La Paz", "Bolivia", "SA Western Standard Time"),
    city("Santiago", "Chile", "Pacific SA Standard Time"),
    city("Buenos Aires", "Argentina", "Argentina Standard Time"),
    city("Montevideo", "Uruguay", "Montevideo Standard Time"),
    city("Asunción", "Paraguay", "Paraguay Standard Time"),
    city("Nuuk", "Greenland", "Greenland Standard Time"),
    city("London", "United Kingdom", "GMT Standard Time"),
    city("Dublin", "Ireland", "GMT Standard Time"),
    city("Reykjavík", "Iceland", "Greenwich Standard Time"),
    city("Paris", "France", ROMANCE),
    city("Madrid", "Spain", ROMANCE),
    city("Barcelona", "Spain", ROMANCE),
    city("Brussels", "Belgium", ROMANCE),
    city("Copenhagen", "Denmark", ROMANCE),
    city("Amsterdam", "Netherlands", W_EUROPE),
    city("Berlin", "Germany", W_EUROPE),
    city("Munich", "Germany", W_EUROPE),
    city("Rome", "Italy", W_EUROPE),
    city("Milan", "Italy", W_EUROPE),
    city("Vienna", "Austria", W_EUROPE),
    city("Zurich", "Switzerland", W_EUROPE),
    city("Geneva", "Switzerland", W_EUROPE),
    city("Stockholm", "Sweden", W_EUROPE),
    city("Oslo", "Norway", W_EUROPE),
    city("Prague", "Czechia", "Central Europe Standard Time"),
    city("Budapest", "Hungary", "Central Europe Standard Time"),
    city("Warsaw", "Poland", "Central European Standard Time"),
    city("Athens", "Greece", "GTB Standard Time"),
    city("Bucharest", "Romania", "GTB Standard Time"),
    city("Helsinki", "Finland", "FLE Standard Time"),
    city("Kyiv", "Ukraine", "FLE Standard Time"),
    city("Istanbul", "Turkey", "Turkey Standard Time"),
    city("Moscow", "Russia", "Russian Standard Time"),
    city("Cairo", "Egypt", "Egypt Standard Time"),
    city("Casablanca", "Morocco", "Morocco Standard Time"),
    city("Accra", "Ghana", "Greenwich Standard Time"),
    city("Lagos", "Nigeria", "W. Central Africa Standard Time"),
    city("Luanda", "Angola", "W. Central Africa Standard Time"),
    city("Nairobi", "Kenya", "E. Africa Standard Time"),
    city("Johannesburg", "South Africa", "South Africa Standard Time"),
    city("Cape Town", "South Africa", "South Africa Standard Time"),
    city("Maputo", "Mozambique", "South Africa Standard Time"),
    city("Praia", "Cape Verde", "Cape Verde Standard Time"),
    city("Jerusalem", "Israel", "Israel Standard Time"),
    city("Tel Aviv", "Israel", "Israel Standard Time"),
    city("Dubai", "United Arab Emirates", "Arabian Standard Time"),
    city("Doha", "Qatar", "Arab Standard Time"),
    city("Riyadh", "Saudi Arabia", "Arab Standard Time"),
    city("Tehran", "Iran", "Iran Standard Time"),
    city("Karachi", "Pakistan", "Pakistan Standard Time"),
    city("New Delhi", "India", "India Standard Time"),
    city("Mumbai", "India", "India Standard Time"),
    city("Bangalore", "India", "India Standard Time"),
    city("Kathmandu", "Nepal", "Nepal Standard Time"),
    city("Dhaka", "Bangladesh", "Bangladesh Standard Time"),
    city("Bangkok", "Thailand", "SE Asia Standard Time"),
    city("Jakarta", "Indonesia", "SE Asia Standard Time"),
    city("Hanoi", "Vietnam", "SE Asia Standard Time"),
    city("Singapore", "Singapore", "Singapore Standard Time"),
    city("Kuala Lumpur", "Malaysia", "Singapore Standard Time"),
    city("Manila", "Philippines", "Singapore Standard Time"),
    city("Hong Kong", "China", "China Standard Time"),
    city("Beijing", "China", "China Standard Time"),
    city("Shanghai", "China", "China Standard Time"),
    city("Taipei", "Taiwan", "Taipei Standard Time"),
    city("Seoul", "South Korea", "Korea Standard Time"),
    city("Tokyo", "Japan", "Tokyo Standard Time"),
    city("Osaka", "Japan", "Tokyo Standard Time"),
    city("Sydney", "Australia", "AUS Eastern Standard Time"),
    city("Melbourne", "Australia", "AUS Eastern Standard Time"),
    city("Brisbane", "Australia", "E. Australia Standard Time"),
    city("Adelaide", "Australia", "Cen. Australia Standard Time"),
    city("Perth", "Australia", "W. Australia Standard Time"),
    city("Auckland", "New Zealand", "New Zealand Standard Time"),
    city("UTC", "Coordinated Universal Time", "UTC"),
];

/// Cities known all over, by their English names, for what is shown before any was chosen.
pub const SAMPLE_CITIES: [&str; 4] = ["New York", "London", "Tokyo", "Paris"];
/// And one for its weather.
pub const SAMPLE_WEATHER_CITY: &str = "Rio de Janeiro";

/// The city a world clock keeps, by its English name.
pub fn find_city(name_en: &str) -> Option<&'static City> {
    CITIES.iter().find(|city| city.name_en == name_en)
}

/// Lower case, without accents: what search compares.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            ch => ch,
        })
        .collect()
}

/// How well `name` answers `query` (both folded): from its start, from a word's start, or
/// anywhere in it.
fn rank(name: &str, query: &str) -> Option<u8> {
    if name.starts_with(query) {
        Some(0)
    } else if name
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| word.starts_with(query))
    {
        Some(1)
    } else if name.contains(query) {
        Some(3)
    } else {
        None
    }
}

/// The cities whose name (in either language) or country answers `query`, best first and
/// then alphabetically by their name in `lang`. Every city, alphabetically, for no query.
pub fn search_cities(query: &str, lang: Language) -> Vec<&'static City> {
    let query = fold(query.trim());
    let mut found: Vec<(u8, String, &'static City)> = CITIES
        .iter()
        .filter_map(|city| {
            let shown = fold(city.name(lang));
            let score = if query.is_empty() {
                Some(0)
            } else {
                [
                    rank(&shown, &query),
                    rank(&fold(city.country(lang)), &query).map(|score| score + 2),
                ]
                .into_iter()
                .flatten()
                .min()
            };
            score.map(|score| (score, shown, city))
        })
        .collect();
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    found.into_iter().map(|(_, _, city)| city).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_city_has_names_a_zone_and_one_entry() {
        for (index, city) in CITIES.iter().enumerate() {
            assert!(!city.name_en.is_empty());
            assert!(!city.zone.is_empty(), "{}", city.name_en);
            assert!(
                CITIES[..index]
                    .iter()
                    .all(|other| other.name_en != city.name_en),
                "{} twice",
                city.name_en
            );
        }
        assert!(find_city("Atlantis").is_none());
        assert!(SAMPLE_CITIES.iter().chain([&SAMPLE_WEATHER_CITY]).all(|name| find_city(name).is_some()));
    }

    #[test]
    fn search_ignores_case_and_accents_and_ranks_the_start_of_a_name_first() {
        let names = |query: &str, lang: Language| -> Vec<&str> {
            search_cities(query, lang)
                .into_iter()
                .map(|city| city.name(lang))
                .collect()
        };
        assert_eq!(names("TOKYO", Language::EnUs), ["Tokyo"]);
        assert_eq!(names("sao", Language::EnUs), ["São Paulo"]);
        // A word inside the name: "Paulo" finds São Paulo.
        assert!(names("paulo", Language::EnUs).contains(&"São Paulo"));
        // By country, after the names.
        let japan = names("japan", Language::EnUs);
        assert_eq!(japan, ["Osaka", "Tokyo"]);
        let new = names("new", Language::EnUs);
        assert_eq!(new[..2], ["New Delhi", "New York"]);
        assert!(names("zzz", Language::EnUs).is_empty());
        // No query lists everything, alphabetically.
        let all = names("", Language::EnUs);
        assert_eq!(all.len(), CITIES.len());
        assert_eq!(all[0], "Accra");
    }
}
