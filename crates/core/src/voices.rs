//! Where the singer of a new song comes from: an accent of English, or another language. It is said to the
//! music model in words, so it is a wish and not a setting. Never the name of a person who sings.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Origin {
    pub group: usize,
    pub name: &'static str,
    /// As the model is told.
    say: &'static str,
    /// As the music model and its word list call the language.
    pub code: &'static str,
    /// What the words have to be written in. Empty: English.
    pub tongue: &'static str,
}

pub const GROUPS: [&str; 4] = ["BRITAIN + IRELAND", "MORE ENGLISH", "EUROPE", "THE WORLD"];
pub const SINGERS: [&str; 4] = ["ANYONE", "A MAN", "A WOMAN", "TWO TOGETHER"];

const fn en(group: usize, name: &'static str, say: &'static str) -> Origin {
    Origin { group, name, say, code: "en", tongue: "" }
}

const fn of(group: usize, name: &'static str, say: &'static str, code: &'static str, tongue: &'static str) -> Origin {
    Origin { group, name, say, code, tongue }
}

pub const ORIGINS: [Origin; 51] = [
    en(0, "LONDON", "from London, unmistakable English accent, London vowels, soft dropped r sounds"),
    en(0, "NORTHERN ENGLAND", "from the north of England, strong Northern English accent, flat Yorkshire and Manchester vowels"),
    en(0, "WEST COUNTRY", "from the west of England, warm West Country accent"),
    en(0, "CLEAR ENGLISH", "from England, clear standard British English pronunciation, every word distinct"),
    en(0, "SCOTTISH", "from Scotland, strong Scottish accent, rolled r sounds"),
    en(0, "WELSH", "from Wales, lilting Welsh accent"),
    en(0, "IRISH", "from Ireland, soft Irish accent"),
    en(0, "NORTHERN IRISH", "from Belfast, Northern Irish accent"),
    en(1, "AMERICAN", "from the United States, American accent"),
    en(1, "AMERICAN SOUTH", "from the American South, slow Southern drawl"),
    en(1, "AUSTRALIAN", "from Australia, Australian accent"),
    en(1, "NEW ZEALAND", "from New Zealand, New Zealand accent"),
    en(1, "JAMAICAN", "from Jamaica, Jamaican accent"),
    en(1, "SOUTH AFRICAN", "from South Africa, South African accent"),
    en(1, "NIGERIAN", "from Nigeria, Nigerian English accent"),
    en(1, "INDIAN", "from India, Indian English accent"),
    of(2, "FRENCH", "from France, sings in French", "fr", "French"),
    of(2, "SPANISH", "from Spain, sings in Spanish", "es", "Spanish"),
    of(2, "ITALIAN", "from Italy, sings in Italian", "it", "Italian"),
    of(2, "PORTUGUESE", "from Portugal, sings in European Portuguese", "pt", "European Portuguese"),
    of(2, "GERMAN", "from Germany, sings in German", "de", "German"),
    of(2, "DUTCH", "from the Netherlands, sings in Dutch", "nl", "Dutch"),
    of(2, "SWEDISH", "from Sweden, sings in Swedish", "sv", "Swedish"),
    of(2, "NORWEGIAN", "from Norway, sings in Norwegian", "no", "Norwegian"),
    of(2, "POLISH", "from Poland, sings in Polish", "pl", "Polish"),
    of(2, "CZECH", "from Czechia, sings in Czech", "cs", "Czech"),
    of(2, "MONTENEGRIN", "from Montenegro, sings in Montenegrin", "sr", "Montenegrin, in Latin letters"),
    of(2, "SERBIAN", "from Serbia, sings in Serbian", "sr", "Serbian, in Latin letters"),
    of(2, "CROATIAN", "from Croatia, sings in Croatian", "hr", "Croatian"),
    of(2, "GREEK", "from Greece, sings in Greek", "el", "Greek"),
    of(2, "RUSSIAN", "from Russia, sings in Russian", "ru", "Russian"),
    of(2, "UKRAINIAN", "from Ukraine, sings in Ukrainian", "uk", "Ukrainian"),
    of(2, "HUNGARIAN", "from Hungary, sings in Hungarian", "hu", "Hungarian"),
    of(2, "ROMANIAN", "from Romania, sings in Romanian", "ro", "Romanian"),
    of(3, "ARABIC", "from the Arab world, sings in Arabic", "ar", "Arabic"),
    of(3, "HEBREW", "from Israel, sings in Hebrew", "he", "Hebrew"),
    of(3, "PERSIAN", "from Iran, sings in Persian", "fa", "Persian"),
    of(3, "TURKISH", "from Turkey, sings in Turkish", "tr", "Turkish"),
    of(3, "HINDI", "from India, sings in Hindi", "hi", "Hindi"),
    of(3, "PUNJABI", "from the Punjab, sings in Punjabi", "pa", "Punjabi"),
    of(3, "BENGALI", "from Bengal, sings in Bengali", "bn", "Bengali"),
    of(3, "TAMIL", "from Tamil Nadu, sings in Tamil", "ta", "Tamil"),
    of(3, "CHINESE", "from China, sings in Mandarin Chinese", "zh", "Mandarin Chinese"),
    of(3, "CANTONESE", "from Hong Kong, sings in Cantonese", "yue", "Cantonese"),
    of(3, "JAPANESE", "from Japan, sings in Japanese", "ja", "Japanese"),
    of(3, "KOREAN", "from Korea, sings in Korean", "ko", "Korean"),
    of(3, "VIETNAMESE", "from Vietnam, sings in Vietnamese", "vi", "Vietnamese"),
    of(3, "INDONESIAN", "from Indonesia, sings in Indonesian", "id", "Indonesian"),
    of(3, "SWAHILI", "from East Africa, sings in Swahili", "sw", "Swahili"),
    of(3, "BRAZILIAN", "from Brazil, sings in Brazilian Portuguese", "pt", "Brazilian Portuguese"),
    of(3, "LATIN AMERICAN", "from Latin America, sings in Latin American Spanish", "es", "Latin American Spanish"),
];

pub fn find(name: &str) -> Option<&'static Origin> {
    ORIGINS.iter().find(|o| o.name == name)
}

/// Who sings, as the model is told. Empty if nobody said anything about it.
pub fn told(from: Option<&Origin>, singer: u8) -> String {
    let who = match (singer, from) {
        (1, _) => "Male singer",
        (2, _) => "Female singer",
        (3, _) => "Male and female singers together",
        (_, Some(_)) => "Singer",
        _ => return String::new(),
    };
    from.map_or(who.into(), |o| format!("{who} {}", o.say))
}

/// On a key.
pub fn label(from: Option<&Origin>, singer: u8) -> String {
    let who = SINGERS[usize::from(singer).min(SINGERS.len() - 1)];
    match (from, singer) {
        (None, 0) => "ANY VOICE".into(),
        (None, _) => who.into(),
        (Some(o), 0) => o.name.into(),
        (Some(o), _) => format!("{}, {who}", o.name),
    }
}

/// What the writer of the words has to know.
pub fn for_words(o: &Origin) -> String {
    if o.tongue.is_empty() {
        format!("The singer is {}. Use words and turns of phrase people there use, spelled as in a dictionary.\n", o.say)
    } else {
        format!("Write all the words and the title in {}. Only the marks in square brackets stay English.\n", o.tongue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_origin_can_be_found_and_fits_its_page() {
        for (i, o) in ORIGINS.iter().enumerate() {
            assert_eq!(find(o.name), Some(o));
            assert!(ORIGINS[..i].iter().all(|x| x.name != o.name && x.group <= o.group), "{}", o.name);
            assert_eq!(o.code == "en", o.tongue.is_empty(), "{}", o.name);
        }
        for (g, name) in GROUPS.iter().enumerate() {
            assert!((1..=18).contains(&ORIGINS.iter().filter(|o| o.group == g).count()), "{}", name);
        }
    }

    #[test]
    fn the_model_hears_where_the_singer_is_from() {
        let o = find("LONDON");
        assert!(told(o, 2).starts_with("Female singer from London"));
        assert_eq!(told(None, 0), "");
        assert_eq!((label(o, 1), label(None, 0), label(None, 2)), ("LONDON, A MAN".into(), "ANY VOICE".into(), "A WOMAN".into()));
        assert!(for_words(find("MONTENEGRIN").unwrap()).contains("Montenegrin"));
    }
}
