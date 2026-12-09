// Розбір «мертвого логу» творців: функції з ЛР5, перенесені в ядро.

// Рівень 1. Публічна сигнатура та сама, що в каркасі; змінено лише внутрішню
// `process`: вона позичає рядок, тому `log` лишається живим для другого використання.
pub fn decode_fragment(log: String) -> String {
    let decoded = process(&log);
    format!("{} / оригінал: {}", decoded, log)
}

fn process(s: &str) -> String {
    s.to_uppercase()
}

// Рівень 2. Результат — одне з двох вхідних посилань, і яке саме, відомо лише під час
// виконання. `'a` каже компілятору: результат живе не довше за коротше з двох входів.
pub fn pick_longer_coordinate<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() {
        a
    } else {
        b
    }
}

// Рівень 3. Фрагменти лише читаються, тож функція бере зріз позичено і робить
// рівно одне виділення пам'яті на фрагмент: новий рядок від `to_uppercase`.
pub fn decode_all(fragments: &[String]) -> Vec<String> {
    fragments.iter().map(|f| f.to_uppercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    // Фікстура: справжні рядки логу місії, з яких бенчмарк набирає 50 000 фрагментів.
    const MISSION_LOG: &str = include_str!("../fixtures/mission-log.txt");

    // Версія до рефакторингу (як у каркасі ЛР5), лишена тільки для порівняння.
    fn decode_all_cloned(fragments: Vec<String>) -> Vec<String> {
        let mut result = Vec::new();
        for f in fragments.clone() {
            let up = f.clone().to_uppercase();
            result.push(up.clone());
        }
        result
    }

    fn fixture_fragments(count: usize) -> Vec<String> {
        let lines: Vec<&str> = MISSION_LOG.lines().filter(|l| !l.trim().is_empty()).collect();
        (0..count).map(|i| format!("{} #{i}", lines[i % lines.len()])).collect()
    }

    #[test]
    fn decode_fragment_smoke() {
        let out = decode_fragment(String::from("b7-coords"));
        assert!(out.contains("B7-COORDS"), "немає декодованого фрагмента: {out}");
        assert!(out.contains("b7-coords"), "немає оригінального фрагмента: {out}");
    }

    #[test]
    fn picks_the_longer_one() {
        assert_eq!(pick_longer_coordinate("50.45N", "30.5234E"), "30.5234E");
    }

    #[test]
    fn equal_length_returns_first() {
        assert_eq!(pick_longer_coordinate("50.45N", "30.52E"), "50.45N");
    }

    #[test]
    fn decode_all_keeps_order_and_case() {
        let out = decode_all(&[String::from("a1"), String::from("b2")]);
        assert_eq!(out, vec![String::from("A1"), String::from("B2")]);
    }

    #[test]
    fn decode_all_matches_old_version_on_fixture() {
        let fragments = fixture_fragments(1_000);
        assert_eq!(decode_all(&fragments), decode_all_cloned(fragments.clone()));
    }

    fn median(mut runs: Vec<Duration>) -> Duration {
        runs.sort();
        runs[runs.len() / 2]
    }

    // Мікробенчмарк: cargo test --release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_decode_all() {
        let fragments = fixture_fragments(50_000);
        let mut before = Vec::new();
        let mut after = Vec::new();
        for _ in 0..7 {
            // Копія входу для старої версії готується до старту таймера.
            let input = fragments.clone();
            let t = Instant::now();
            let out = decode_all_cloned(input);
            before.push(t.elapsed());
            assert_eq!(out.len(), fragments.len());

            let t = Instant::now();
            let out = decode_all(&fragments);
            after.push(t.elapsed());
            assert_eq!(out.len(), fragments.len());
        }
        let (b, a) = (median(before), median(after));
        println!("decode_all до:    {} фрагментів за {b:?} (медіана 7 запусків)", fragments.len());
        println!("decode_all після: {} фрагментів за {a:?} (медіана 7 запусків)", fragments.len());
        println!("пришвидшення: {:.2}x", b.as_secs_f64() / a.as_secs_f64());
    }
}
