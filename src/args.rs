use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Parser)]
#[command(version, about)]
pub struct Options {
    #[arg(
        long,
        env = "WIFI_RECOVERY_URL",
        default_value = "http://127.0.0.1:8080",
        global = true
    )]
    pub server: String,
    #[arg(long, global = true)]
    pub json: bool,
    #[arg(long, global = true, conflicts_with = "json")]
    pub details: bool,
    /// Seconds between watch requests (0.1–3600); independent of engine progress emission.
    #[arg(long, default_value="2", global=true, value_parser=interval)]
    pub poll_interval: f64,
    #[command(subcommand)]
    pub command: Action,
}

impl Options {
    pub fn parse_ordered() -> Self {
        let matches = Self::command().get_matches();
        let mut options = Self::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
        options.source_order(&matches);
        options
    }

    pub fn source_order(&mut self, matches: &clap::ArgMatches) {
        let Some((_, command)) = matches.subcommand() else {
            return;
        };
        let search = match &mut self.command {
            Action::Submit(args) => &mut args.request.search,
            Action::Preview(args) => &mut args.request.search,
            _ => return,
        };
        let mut sources = Vec::new();
        if let Some(indices) = command.indices_of("mask") {
            sources.extend(
                indices
                    .zip(search.mask.iter())
                    .map(|(index, value)| (index, Source::Mask(value.clone()))),
            );
        }
        if let Some(indices) = command.indices_of("mask_file") {
            sources.extend(
                indices
                    .zip(search.mask_file.iter())
                    .map(|(index, path)| (index, Source::File(path.clone()))),
            );
        }
        sources.sort_by_key(|(index, _)| *index);
        search.sources = sources.into_iter().map(|(_, value)| value).collect();
    }
}

#[derive(Subcommand)]
pub enum Action {
    Info {
        #[arg(long)]
        watch: bool,
    },
    Preview(Preview),
    Submit(Submission),
    Jobs,
    Status {
        id: String,
    },
    Watch {
        id: String,
    },
    Stop {
        id: String,
    },
    Resume(Resume),
    Result {
        id: String,
        #[arg(long)]
        results_file: Option<PathBuf>,
    },
    Delete {
        id: String,
        #[arg(long)]
        yes: bool,
    },
    Wordlists {
        #[command(subcommand)]
        command: Wordlists,
    },
}

#[derive(Clone, Debug)]
pub enum Source {
    Mask(String),
    File(PathBuf),
}

#[derive(Args, Debug)]
pub struct Search {
    #[arg(long, value_parser=["wordlist","mask","append","prepend"])]
    pub mode: String,
    #[arg(long)]
    pub wordlist_id: Vec<String>,
    #[arg(long, value_parser=["text","hex"])]
    pub wordlist_format: Option<String>,
    /// Mask, including bounded repetition such as ?H{10} or ?d{0,4} (without --increment).
    #[arg(long)]
    pub mask: Vec<String>,
    #[arg(long)]
    pub mask_file: Vec<PathBuf>,
    #[arg(skip)]
    pub sources: Vec<Source>,
    #[arg(long)]
    pub charset1: Option<String>,
    #[arg(long)]
    pub charset2: Option<String>,
    #[arg(long)]
    pub charset3: Option<String>,
    #[arg(long)]
    pub charset4: Option<String>,
    /// Expand each mask in ascending byte length; 0 includes the original word in hybrids.
    #[arg(long)]
    pub increment: bool,
    #[arg(long, requires="increment", value_parser=clap::value_parser!(u8).range(0..=63))]
    pub increment_min: Option<u8>,
    #[arg(long, requires="increment", value_parser=clap::value_parser!(u8).range(0..=63))]
    pub increment_max: Option<u8>,
    #[arg(long, default_value_t = 0)]
    pub candidate_offset: u64,
    #[arg(long, default_value_t = 0)]
    pub candidate_limit: u64,
    #[arg(long, default_value="0", value_parser=duration)]
    pub time_limit: u64,
    #[arg(long, value_parser=clap::value_parser!(u32).range(0..=1024))]
    pub nonce_error_corrections: Option<u32>,
}

#[derive(Args, Debug, Default, serde::Serialize)]
pub struct Execution {
    #[arg(long, value_parser=["cpu","opencl","vulkan","hip"])]
    pub backend: Option<String>,
    #[arg(long)]
    pub device_index: Option<u32>,
    #[arg(long, value_parser=clap::value_parser!(u32).range(1..=64))]
    pub cpu_threads: Option<u32>,
    #[arg(long, value_parser=clap::value_parser!(u32).range(1..=262144))]
    pub batch_size: Option<u32>,
    #[arg(long, value_parser=clap::value_parser!(u32).range(1..=256))]
    pub workgroup_size: Option<u32>,
    #[arg(long, value_parser=clap::value_parser!(u32).range(1..=1024))]
    pub pbkdf2_chunk_size: Option<u32>,
    #[arg(long, value_parser=clap::value_parser!(u32).range(1..=3600))]
    #[serde(rename = "progress_interval_seconds")]
    pub progress_interval: Option<u32>,
    /// Permit a software Vulkan implementation; use =false to disable on resume.
    #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="true")]
    pub allow_software_vulkan: Option<bool>,
}

#[derive(Args)]
pub struct Request {
    #[command(flatten)]
    pub conversion: crate::conversion::Arguments,
    #[command(flatten)]
    pub search: Search,
    #[command(flatten)]
    pub execution: Execution,
    #[arg(long)]
    pub kernel_file: Option<PathBuf>,
}

#[derive(Args)]
pub struct Submission {
    pub file: PathBuf,
    #[command(flatten)]
    pub request: Request,
    #[arg(long)]
    pub request_id: Option<Uuid>,
}

#[derive(Args)]
pub struct Preview {
    #[arg(long)]
    pub input: Option<PathBuf>,
    #[command(flatten)]
    pub request: Request,
}

#[derive(Args)]
pub struct Resume {
    pub id: String,
    #[command(flatten)]
    pub execution: Execution,
    #[arg(long)]
    pub candidate_limit: Option<u64>,
    #[arg(long, value_parser=duration)]
    pub time_limit: Option<u64>,
}

#[derive(Subcommand)]
pub enum Wordlists {
    Catalog {
        #[arg(long)]
        catalog_id: Option<String>,
    },
    Files {
        #[arg(long)]
        catalog_id: String,
    },
    List,
    Info {
        id: String,
    },
    Download {
        #[arg(long)]
        catalog_id: String,
    },
    Unpack {
        #[arg(long)]
        catalog_id: String,
    },
    Register {
        #[arg(long)]
        catalog_id: String,
        #[arg(long)]
        file: String,
        #[arg(long, value_parser=["text","hex"])]
        wordlist_format: String,
    },
    Prepare {
        #[arg(long)]
        catalog_id: String,
        /// Ordered case choices, comma-separated or repeated; no duplicates. Capitalize uppercases the first character and lowercases the rest.
        #[arg(long, required=true, value_delimiter=',', value_parser=["original","lower","capitalize","upper"])]
        case: Vec<String>,
        /// After casing: original keeps native spelling; ascii maps Lithuanian letters (skipping unmapped non-ASCII); both keeps both.
        #[arg(long, value_parser=["original","ascii","both"])]
        transliteration: String,
        /// Keep plain forms after casing/transliteration and add one combined leet variant: a/A=4, e/E=3, i/I=1, o/O=0, s/S=5, t/T=7.
        #[arg(long, conflicts_with = "substitute")]
        leet: bool,
        /// Repeatable, case-sensitive ASCII letter=character; all replacements apply together.
        #[arg(long, action = clap::ArgAction::Append)]
        substitute: Vec<String>,
        /// Positive UTF-8 byte cap on transformed words; omitted means no cap. No minimum or final-password filter.
        #[arg(long)]
        max_word_bytes: Option<u32>,
    },
    Delete {
        id: String,
        #[arg(long)]
        yes: bool,
    },
    /// Show the latest task. Ctrl+C during watch detaches without cancelling server work.
    Task {
        #[arg(long)]
        watch: bool,
    },
    Cancel {
        id: Uuid,
    },
}

fn interval(text: &str) -> Result<f64, String> {
    text.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && (0.1..=3600.0).contains(n))
        .ok_or_else(|| "Polling interval must be 0.1-3600 seconds".into())
}

fn duration(text: &str) -> Result<u64, String> {
    let (number, scale) = match text.as_bytes().last() {
        Some(b's') => (&text[..text.len() - 1], 1),
        Some(b'm') => (&text[..text.len() - 1], 60),
        Some(b'h') => (&text[..text.len() - 1], 3600),
        _ => (text, 1),
    };
    number
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(scale))
        .filter(|n| *n <= 100 * 366 * 24 * 3600)
        .ok_or_else(|| {
            "Time limit must be whole seconds, optionally s/m/h, up to 100 years; 0 is unlimited"
                .into()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordering_and_zero_hybrid_are_explicit() {
        let matches = Options::command()
            .try_get_matches_from([
                "client",
                "submit",
                "input",
                "--mode",
                "append",
                "--wordlist-id",
                "id",
                "--mask",
                "?d",
                "--mask-file",
                "two.txt",
                "--mask",
                "?H",
                "--increment",
                "--increment-min",
                "0",
                "--increment-max",
                "4",
                "--time-limit",
                "48h",
            ])
            .unwrap();
        let mut parsed = Options::from_arg_matches(&matches).unwrap();
        parsed.source_order(&matches);
        let Action::Submit(submit) = parsed.command else {
            panic!("Not submit")
        };
        assert!(matches!(
            &submit.request.search.sources[..],
            [Source::Mask(_), Source::File(_), Source::Mask(_)]
        ));
        assert_eq!(submit.request.search.time_limit, 172800);
        assert_eq!(submit.request.search.increment_min, Some(0));
    }
    #[test]
    fn legacy_options_and_overflow_are_rejected() {
        for flag in ["--pattern", "--runtime", "--limit", "--interval", "--cpu"] {
            assert!(
                Options::try_parse_from(["client", "submit", "input", "--mode", "mask", flag, "1"])
                    .is_err()
            );
        }
        assert!(Options::try_parse_from(["client", "pattern", "preview", "password"]).is_err());
        assert!(duration("18446744073709551615h").is_err());
        assert!(interval("NaN").is_err());
    }
}
