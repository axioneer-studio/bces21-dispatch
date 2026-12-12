//! `difflib.SequenceMatcher(None, a, b).ratio()` de Python, sans « junk »
//! (les mots comparés font moins de 200 caractères : pas d'autojunk).

/// Bloc commun le plus long de `a[alo..ahi]` et `b[blo..bhi]` : (i, j, taille).
/// À taille égale, celui qui commence le plus tôt dans `a`, puis dans `b`.
// Indices partagés entre `a`, `b` et les lignes de la table, comme difflib.
#[allow(clippy::needless_range_loop)]
fn longest_match(
    a: &[char],
    b: &[char],
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    let (mut best_i, mut best_j, mut best_size) = (alo, blo, 0);
    // Longueur du bloc qui finit en (i - 1, j - 1), ligne précédente.
    let mut previous = vec![0usize; bhi + 1];
    for i in alo..ahi {
        let mut current = vec![0usize; bhi + 1];
        for j in blo..bhi {
            if a[i] == b[j] {
                let size = if j > blo {
                    previous[j]
                } else {
                    0
                } + 1;
                current[j + 1] = size;
                if size > best_size {
                    best_i = i + 1 - size;
                    best_j = j + 1 - size;
                    best_size = size;
                }
            }
        }
        previous = current;
    }
    (best_i, best_j, best_size)
}

fn matched_chars(a: &[char], b: &[char]) -> usize {
    let mut total = 0;
    let mut queue = vec![(0, a.len(), 0, b.len())];
    while let Some((alo, ahi, blo, bhi)) = queue.pop() {
        let (i, j, size) = longest_match(a, b, alo, ahi, blo, bhi);
        if size == 0 {
            continue;
        }
        total += size;
        if alo < i && blo < j {
            queue.push((alo, i, blo, j));
        }
        if i + size < ahi && j + size < bhi {
            queue.push((i + size, ahi, j + size, bhi));
        }
    }
    total
}

/// Ressemblance de 0 à 1 : 2 × caractères en commun / longueur totale.
pub fn ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let length = a.len() + b.len();
    if length == 0 {
        return 1.0;
    }
    2.0 * matched_chars(&a, &b) as f64 / length as f64
}

#[cfg(test)]
mod tests {
    use super::ratio;

    #[test]
    fn ratios_match_python() {
        // Valeurs de difflib.SequenceMatcher(None, a, b).ratio().
        assert!((ratio("ordonance", "ordonnance") - 0.9473684210526315).abs() < 1e-12);
        assert!((ratio("abcd", "bcde") - 0.75).abs() < 1e-12);
        assert!((ratio("brouillon", "bouillon") - 0.9411764705882353).abs() < 1e-12);
        assert_eq!(ratio("abc", "xyz"), 0.0);
        assert_eq!(ratio("", ""), 1.0);
    }
}
