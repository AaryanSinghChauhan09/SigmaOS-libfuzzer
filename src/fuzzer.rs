//! libFuzzer option model.
//!
//! Parses the libFuzzer flag surface (`-max_len=N`, `-runs=N`,
//! `-artifact_prefix=PATH`, `-dict=FILE`, `-jobs=N`, `-fork=N`,
//! `-merge=1`, corpus dirs as positionals), validates value ranges,
//! and computes effective run parameters (timeouts, malloc limits).

use std::path::PathBuf;

/// Parsed libFuzzer invocation.
#[derive(Debug, Clone, Default)]
pub struct FuzzOptions {
    /// Positional corpus directories / files.
    pub corpus_dirs: Vec<PathBuf>,
    /// `-max_len=N` input size cap.
    pub max_len: Option<u64>,
    /// `-len_control=N` (0 disables, default 100).
    pub len_control: Option<u64>,
    /// `-runs=N` total runs before exit.
    pub runs: Option<u64>,
    /// `-max_total_time=N` seconds.
    pub max_total_time: Option<u64>,
    /// `-timeout=N` per-input seconds.
    pub timeout: Option<u64>,
    /// `-rss_limit_mb=N`.
    pub rss_limit_mb: Option<u64>,
    /// `-malloc_limit_mb=N`.
    pub malloc_limit_mb: Option<u64>,
    /// `-artifact_prefix=PATH` crash artifact dir.
    pub artifact_prefix: Option<PathBuf>,
    /// `-dict=FILE` dictionary files.
    pub dicts: Vec<PathBuf>,
    /// `-jobs=N` parallel jobs.
    pub jobs: Option<u32>,
    /// `-workers=N`.
    pub workers: Option<u32>,
    /// `-fork=N` fork-mode child count.
    pub fork: Option<u32>,
    /// `-ignore_crashes=1`, `-ignore_ooms`, `-ignore_timeouts`.
    pub ignore_crashes: bool,
    pub ignore_ooms: bool,
    pub ignore_timeouts: bool,
    /// `-use_value_profile=1`.
    pub use_value_profile: bool,
    /// `-entropic=1` (default on).
    pub entropic: Option<bool>,
    /// `-reduce_inputs=1` (default on).
    pub reduce_inputs: Option<bool>,
    /// `-merge=1` control-file merge mode.
    pub merge: bool,
    /// `-merge_control_file=PATH`.
    pub merge_control_file: Option<PathBuf>,
    /// `-print_pcs`, `-print_coverage`, `-dump_coverage`.
    pub print_pcs: bool,
    pub print_coverage: bool,
    pub dump_coverage: bool,
    /// `-detect_leaks=0|1`.
    pub detect_leaks: Option<bool>,
    /// `-close_fd_mask=N`.
    pub close_fd_mask: Option<u32>,
    /// `-help=1`.
    pub help: bool,
    /// `-runs` implied by merge.
    pub unknown_flags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FlagError {
    MissingValue(String),
    BadNumber { flag: String, val: String },
    UnknownFlag(String),
}

/// Numeric flags that take `=N` or ` N`.
const NUM_FLAGS: &[&str] = &[
    "max_len",
    "len_control",
    "runs",
    "max_total_time",
    "timeout",
    "rss_limit_mb",
    "malloc_limit_mb",
    "jobs",
    "workers",
    "fork",
    "close_fd_mask",
    "malloc_limit_mb",
];

/// Bool flags.
const BOOL_FLAGS: &[&str] = &[
    "ignore_crashes",
    "ignore_ooms",
    "ignore_timeouts",
    "use_value_profile",
    "entropic",
    "reduce_inputs",
    "detect_leaks",
    "print_pcs",
    "print_coverage",
    "dump_coverage",
    "help",
    "merge",
];

/// Path flags.
const PATH_FLAGS: &[&str] = &["artifact_prefix", "dict", "merge_control_file"];

/// Parse argv after the binary name (and optional target binary path —
/// libFuzzer convention: `fuzzer [options] [corpus...]`; first non-flag
/// arg is corpus, but conventionally the binary itself is argv[0] and
/// corpus dirs follow).
pub fn parse_args(args: &[String]) -> Result<FuzzOptions, FlagError> {
    let mut o = FuzzOptions::default();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if !a.starts_with('-') {
            o.corpus_dirs.push(PathBuf::from(a));
            i += 1;
            continue;
        }
        // strip leading dashes: -flag or --flag
        let body = a.trim_start_matches('-');
        let (flag, inline_val) = match body.split_once('=') {
            Some((f, v)) => (f.to_string(), Some(v.to_string())),
            None => (body.to_string(), None),
        };
        let get_val = |i: &mut usize| -> Result<String, FlagError> {
            if let Some(v) = inline_val.clone() {
                return Ok(v);
            }
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| FlagError::MissingValue(format!("-{flag}")))
        };
        if NUM_FLAGS.contains(&flag.as_str()) {
            let v = get_val(&mut i)?;
            let n: u64 = v.parse().map_err(|_| FlagError::BadNumber {
                flag: flag.clone(),
                val: v,
            })?;
            match flag.as_str() {
                "max_len" => o.max_len = Some(n),
                "len_control" => o.len_control = Some(n),
                "runs" => o.runs = Some(n),
                "max_total_time" => o.max_total_time = Some(n),
                "timeout" => o.timeout = Some(n),
                "rss_limit_mb" => o.rss_limit_mb = Some(n),
                "malloc_limit_mb" => o.malloc_limit_mb = Some(n),
                "jobs" => o.jobs = Some(n as u32),
                "workers" => o.workers = Some(n as u32),
                "fork" => o.fork = Some(n as u32),
                "close_fd_mask" => o.close_fd_mask = Some(n as u32),
                _ => unreachable!(),
            }
        } else if BOOL_FLAGS.contains(&flag.as_str()) {
            let v = get_val(&mut i)?;
            let b = parse_bool(&v);
            match flag.as_str() {
                "ignore_crashes" => o.ignore_crashes = b,
                "ignore_ooms" => o.ignore_ooms = b,
                "ignore_timeouts" => o.ignore_timeouts = b,
                "use_value_profile" => o.use_value_profile = b,
                "entropic" => o.entropic = Some(b),
                "reduce_inputs" => o.reduce_inputs = Some(b),
                "detect_leaks" => o.detect_leaks = Some(b),
                "print_pcs" => o.print_pcs = b,
                "print_coverage" => o.print_coverage = b,
                "dump_coverage" => o.dump_coverage = b,
                "help" => o.help = b,
                "merge" => o.merge = b,
                _ => unreachable!(),
            }
        } else if PATH_FLAGS.contains(&flag.as_str()) {
            let v = get_val(&mut i)?;
            match flag.as_str() {
                "artifact_prefix" => o.artifact_prefix = Some(PathBuf::from(v)),
                "dict" => o.dicts.push(PathBuf::from(v)),
                "merge_control_file" => o.merge_control_file = Some(PathBuf::from(v)),
                _ => unreachable!(),
            }
        } else {
            // unknown flag: libFuzzer warns but continues; we record
            o.unknown_flags.push(format!("-{flag}"));
        }
        i += 1;
    }
    Ok(o)
}

fn parse_bool(s: &str) -> bool {
    matches!(s, "1" | "true" | "yes" | "on")
}

/// Effective max_len: explicit or default heuristic.
/// libFuzzer default max_len = 4096 when corpus max smaller... model
/// as explicit-or-None with a recommended default constant.
pub const DEFAULT_MAX_LEN: u64 = 4096;
/// libFuzzer default timeout/runs for CI-friendliness.
pub const DEFAULT_TIMEOUT_SEC: u64 = 1200;
pub const DEFAULT_RSS_MB: u64 = 2048;

impl FuzzOptions {
    /// Effective limits with libFuzzer defaults applied.
    pub fn effective(&self) -> Effective {
        Effective {
            max_len: self.max_len.unwrap_or(DEFAULT_MAX_LEN),
            timeout_sec: self.timeout.unwrap_or(DEFAULT_TIMEOUT_SEC),
            rss_limit_mb: self.rss_limit_mb.unwrap_or(DEFAULT_RSS_MB),
            runs: self.runs,
            max_total_time: self.max_total_time,
        }
    }

    /// Validate: merge mode requires a control file or corpus dirs.
    pub fn validate(&self) -> Vec<FlagError> {
        let mut errs = Vec::new();
        if self.merge && self.merge_control_file.is_none() && self.corpus_dirs.len() < 2 {
            errs.push(FlagError::BadNumber {
                flag: "merge".into(),
                val: "requires -merge_control_file or ≥2 corpus dirs".into(),
            });
        }
        if self.max_len == Some(0) {
            errs.push(FlagError::BadNumber {
                flag: "max_len".into(),
                val: "0".into(),
            });
        }
        if let (Some(j), Some(w)) = (self.jobs, self.workers) {
            if j != w {
                errs.push(FlagError::BadNumber {
                    flag: "workers".into(),
                    val: format!("workers={w} should equal jobs={j}"),
                });
            }
        }
        errs
    }
}

/// Resolved runtime parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effective {
    pub max_len: u64,
    pub timeout_sec: u64,
    pub rss_limit_mb: u64,
    pub runs: Option<u64>,
    pub max_total_time: Option<u64>,
}

/// libFuzzer merge control file format:
/// lines of `<sha1-of-input> <path>` produced by -merge=1 first pass.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeEntry {
    pub sha1: String,
    pub path: PathBuf,
}

/// Parse merge control file lines.
pub fn parse_merge_control(text: &str) -> Vec<MergeEntry> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let sha = it.next()?;
            let path = it.next()?;
            if sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()) {
                Some(MergeEntry {
                    sha1: sha.to_string(),
                    path: PathBuf::from(path),
                })
            } else {
                None
            }
        })
        .collect()
}

/// Dictionary file (.dict) format: `"token"` or `kw1="a" kw2="b"`.
/// Returns raw entries for the mutator.
pub fn parse_dict(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // strip optional name= prefix
        let val = line.split_once('=').map(|(_, v)| v).unwrap_or(line);
        let val = val.trim();
        // remove surrounding quotes if balanced
        if val.len() >= 2 && val.starts_with('"') && val.ends_with('"') {
            out.push(val[1..val.len() - 1].to_string());
        } else {
            out.push(val.to_string());
        }
    }
    out
}

/// Entropic schedule note: power schedule for mutation depth.
pub fn entropic_schedule() -> &'static [u64] {
    // approximate libFuzzer entropic power schedule
    &[1, 1, 2, 4, 8, 16]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_flags() {
        let o = parse_args(&args(&[
            "-max_len=4096",
            "-runs=100000",
            "-timeout=25",
            "-rss_limit_mb=4096",
            "-artifact_prefix=/tmp/crash-",
            "-dict=/tmp/d.dict",
            "-jobs=4",
            "-workers=4",
            "-use_value_profile=1",
            "-ignore_crashes=1",
            "corpus1",
            "corpus2",
        ]))
        .unwrap();
        assert_eq!(o.max_len, Some(4096));
        assert_eq!(o.runs, Some(100000));
        assert_eq!(o.timeout, Some(25));
        assert_eq!(o.jobs, Some(4));
        assert!(o.ignore_crashes);
        assert!(o.use_value_profile);
        assert_eq!(o.corpus_dirs.len(), 2);
        assert!(o.validate().is_empty());
    }

    #[test]
    fn space_separated_values() {
        let o = parse_args(&args(&["-max_len", "1024", "-runs", "50"])).unwrap();
        assert_eq!(o.max_len, Some(1024));
        assert_eq!(o.runs, Some(50));
    }

    #[test]
    fn bool_variants() {
        let o = parse_args(&args(&["-ignore_ooms=0", "-entropic=1", "-merge=1"])).unwrap();
        assert!(!o.ignore_ooms);
        assert_eq!(o.entropic, Some(true));
        assert!(o.merge);
    }

    #[test]
    fn errors() {
        assert!(matches!(
            parse_args(&args(&["-max_len"])),
            Err(FlagError::MissingValue(_))
        ));
        assert!(matches!(
            parse_args(&args(&["-max_len=abc"])),
            Err(FlagError::BadNumber { .. })
        ));
        let o = parse_args(&args(&["-merge=1", "one_corpus"])).unwrap();
        assert!(!o.validate().is_empty()); // merge needs control file or 2 dirs
    }

    #[test]
    fn effective_defaults() {
        let o = FuzzOptions::default();
        let e = o.effective();
        assert_eq!(e.max_len, DEFAULT_MAX_LEN);
        assert_eq!(e.timeout_sec, DEFAULT_TIMEOUT_SEC);
        assert_eq!(e.rss_limit_mb, DEFAULT_RSS_MB);
    }

    #[test]
    fn merge_control_parse() {
        let text = "0123456789abcdef0123456789abcdef01234567 /corpus/a\nffffffffffffffffffffffffffffffffffffffff /corpus/b\nnotasha /x\n";
        let entries = parse_merge_control(text);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, PathBuf::from("/corpus/a"));
    }

    #[test]
    fn dict_parse() {
        let text = "# comment\n\"GET / HTTP/1.0\\r\\n\\r\\n\"\nname=\"Content-Type\"\nbare_token\n";
        let d = parse_dict(text);
        assert_eq!(d.len(), 3);
        assert!(d[0].contains("GET /"));
        assert_eq!(d[1], "Content-Type");
        assert_eq!(d[2], "bare_token");
    }

    #[test]
    fn unknown_flags_recorded() {
        let o = parse_args(&args(&["-totally_made_up=1"])).unwrap();
        assert_eq!(o.unknown_flags, vec!["-totally_made_up".to_string()]);
    }
}
