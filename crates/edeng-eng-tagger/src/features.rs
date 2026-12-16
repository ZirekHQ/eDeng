/// How far to each side of a word the features look.
const NEIGHBOURS: [isize; 4] = [-2, -1, 1, 2];
/// The letters of a neighbour that make its ending.
const ENDING: usize = 3;

/// What a classifier knows of the word at `index` of `words`: the two words on
/// each side and their endings, which of these words and the word itself have
/// a capital first letter, and whether the word starts the stretch. Empty when
/// there is no such word.
///
/// The training of a model and its use must take these from the same words.
pub fn features(words: &[&str], index: usize) -> Vec<String> {
    let Some(word) = words.get(index) else {
        return Vec::new();
    };
    let mut features = vec!["bias".to_string()];
    features.extend(capital(word, 0));
    features.extend((index == 0).then(|| "start".to_string()));
    for offset in NEIGHBOURS {
        let near = index.checked_add_signed(offset).and_then(|i| words.get(i));
        neighbour(near.copied(), offset, &mut features);
    }
    features
}

/// The features of the word `offset` away, or of the lack of one.
fn neighbour(word: Option<&str>, offset: isize, features: &mut Vec<String>) {
    let Some(word) = word else {
        features.push(format!("w{offset}="));
        return;
    };
    let lower = word.to_lowercase();
    let ending = lower.char_indices().rev().nth(ENDING - 1);
    let ending = ending.filter(|&(at, _)| at > 0);
    features.extend(
        ending
            .and_then(|(at, _)| lower.get(at..))
            .map(|e| format!("e{offset}={e}")),
    );
    features.extend(capital(word, offset));
    features.push(format!("w{offset}={lower}"));
}

fn capital(word: &str, offset: isize) -> Option<String> {
    let capital = word.chars().next()?.is_uppercase();
    capital.then(|| format!("c{offset}"))
}
