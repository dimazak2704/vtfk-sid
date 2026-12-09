use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use sha2::{Digest, Sha256};

// Модулі ядра. Їхні функції поки викликають лише тести, а main підключить їх у ЛР7.
#[allow(dead_code)]
pub mod logscan;
#[allow(dead_code)]
pub mod guard;

// Джерело сіда: у бою це том місії з ЛР3, у тестах мок.
trait DataSource {
    fn fetch(&self) -> String;
}

// Читає сід із файлу в томі mission-logs.
struct VolumeSource {
    path: PathBuf,
}

impl DataSource for VolumeSource {
    fn fetch(&self) -> String {
        // Немає файлу чи прав: порожній рядок, а рішення ухвалює generate_key_from_source.
        fs::read_to_string(&self.path).unwrap_or_default()
    }
}

// SHA-256 від сіда: 32 байти, записані як 64 hex-символи.
fn generate_key(seed: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

// Порожня відповідь джерела дає порожній ключ, а не хеш порожнього рядка,
// який усім відомий заздалегідь.
fn generate_key_from_source(source: &dyn DataSource) -> String {
    let seed = source.fetch();
    let seed = seed.trim();
    if seed.is_empty() {
        return String::new();
    }
    generate_key(seed)
}

fn main() {
    let data_dir = PathBuf::from(env::var("SIDKIT_DATA_DIR").unwrap_or_else(|_| "/data".to_string()));
    let source = VolumeSource { path: data_dir.join("seed.txt") };

    let key = generate_key_from_source(&source);
    if key.is_empty() {
        eprintln!("Сід не знайдено або він порожній: {}", source.path.display());
        process::exit(1);
    }

    let key_path = data_dir.join("sidkit.key");
    fs::write(&key_path, format!("{key}\n")).expect("не вдалося записати ключ у том");
    println!("Ключ відмички: {key}");
    println!("Записано в {}", key_path.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    // Мок «сервера ТехНови»: віддає заданий сід, нічого не читаючи з диска чи мережі.
    struct MockSource {
        seed: &'static str,
    }

    impl DataSource for MockSource {
        fn fetch(&self) -> String {
            self.seed.to_string()
        }
    }

    #[test]
    fn generate_key_is_deterministic() {
        assert_eq!(generate_key("techno-b7-gamma"), generate_key("techno-b7-gamma"));
    }

    #[test]
    fn generate_key_differs_for_different_seed() {
        assert_ne!(generate_key("techno-b7-gamma"), generate_key("techno-b7-delta"));
    }

    #[test]
    fn generate_key_matches_sha256_test_vector() {
        // Еталонне значення SHA-256("abc") зі стандарту FIPS 180-2.
        assert_eq!(
            generate_key("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn key_from_mock_source_equals_key_from_seed() {
        // Успішний сценарій: мок віддав сід варіанта.
        let mock = MockSource { seed: "techno-b7-gamma" };
        let key = generate_key_from_source(&mock);
        assert_eq!(key, generate_key("techno-b7-gamma"));
        assert_eq!(key.len(), 64);
    }

    #[test]
    fn key_from_mock_ignores_trailing_newline() {
        // Файл у томі закінчується переводом рядка, ключ від цього не змінюється.
        let mock = MockSource { seed: "techno-b7-gamma\n" };
        assert_eq!(generate_key_from_source(&mock), generate_key("techno-b7-gamma"));
    }

    #[test]
    fn empty_answer_from_source_gives_no_key() {
        // Помилковий сценарій: «сервер» відповів порожнім рядком або самими пробілами.
        assert_eq!(generate_key_from_source(&MockSource { seed: "" }), "");
        assert_eq!(generate_key_from_source(&MockSource { seed: " \n" }), "");
    }
}
