//! Arrondis et affichage des nombres, comme côté Python.

/// `round(value, digits)` de Python (arrondi au plus proche, sur la valeur exacte).
pub fn py_round(value: f64, digits: usize) -> f64 {
    format!("{value:.digits$}").parse().unwrap_or(value)
}

/// `f"{value:g}"` de Python : 6 chiffres significatifs, sans zéros inutiles.
pub fn py_general(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if !value.is_finite() {
        return value.to_string();
    }
    let exponent = value.abs().log10().floor() as i32;
    if !(-4..6).contains(&exponent) {
        let text = format!("{value:.5e}");
        let (mantissa, exp) = text.split_once('e').unwrap_or((&text, "0"));
        let mantissa = trim_zeros(mantissa);
        let exp: i32 = exp.parse().unwrap_or(0);
        return format!(
            "{mantissa}e{}{:02}",
            if exp < 0 {
                '-'
            } else {
                '+'
            },
            exp.abs()
        );
    }
    let decimals = (5 - exponent).max(0) as usize;
    trim_zeros(&format!("{value:.decimals$}")).to_owned()
}

fn trim_zeros(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_matches_python() {
        assert_eq!(py_round(2.675, 2), 2.67);
        assert_eq!(py_round(13.25, 1), 13.2);
        assert_eq!(py_round(14.0, 1), 14.0);
    }

    #[test]
    fn general_format_matches_python() {
        assert_eq!(py_general(14.0), "14");
        assert_eq!(py_general(14.5), "14.5");
        assert_eq!(py_general(13.333333333), "13.3333");
        assert_eq!(py_general(0.0), "0");
        assert_eq!(py_general(1234567.0), "1.23457e+06");
        assert_eq!(py_general(0.00001), "1e-05");
    }
}
