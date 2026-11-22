//! transcript: comb a recorded session for the moments a retelling has to
//! get right, and guess who did each one.
//!
//!   transcript comb <session.txt> [--dm LABEL] [--names a,b,c] [--labels LABEL=Name,...] [--out FILE.md]
//!
//! The recorder labels voices, not people, and merges several players into
//! one label. So every line that announces a roll, a spell, an attack or a
//! check is listed with its timestamp and label, plus a guess from the
//! names spoken around it, and a blank column for the table to correct
//! before anyone writes a word. The transcript never enters the repo.

use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub t: u32,
    pub who: String,
    pub text: String,
}

/// `[hh:mm:ss] Speaker: words` -> a Line; anything else is None.
pub fn parse_line(s: &str) -> Option<Line> {
    let s = s.trim();
    let rest = s.strip_prefix('[')?;
    let (stamp, rest) = rest.split_once(']')?;
    let mut parts = stamp.split(':').map(|p| p.parse::<u32>().ok());
    let (h, m, sec) = (parts.next()??, parts.next()??, parts.next()??);
    let (who, text) = rest.trim_start().split_once(':')?;
    Some(Line { t: h * 3600 + m * 60 + sec, who: who.trim().to_string(), text: text.trim().to_string() })
}

pub fn hms(t: u32) -> String { format!("{}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60) }

/// What kind of moment a line is, if any. Order matters: the first match wins.
const TAGS: &[(&str, &[&str])] = &[
    ("crit", &["nat 20", "natural 20", "nat twenty", "natural twenty", "critical", " crit"]),
    ("fumble", &["nat 1", "natural 1", "natural one", "nat one"]),
    ("cast", &["i cast", "i'm casting", "i'll cast", "casting ", "eldritch blast", "guiding bolt", "healing word", "sacred flame", "fire bolt", "magic missile", "misty step", "hold person", "faerie fire", "hunter's mark", "smite", "bless", "shatter", "sleep on", "mind sliver", "hex "]),
    ("attack", &["i attack", "i'll attack", "to hit", "that hits", "does that hit", "i swing", "i shoot", "i fire", "crossbow", "longbow", "longsword", "hammer"]),
    ("damage", &["damage", "points of", "takes "]),
    ("save", &["saving throw", " save", "wisdom save", "dex save", "con save", "constitution save"]),
    ("check", &["perception", "investigation", "insight", "medicine", "stealth", "arcana", "religion", "survival", "athletics", "persuasion", "deception", "intimidation", "animal handling", "nature", "history", "sleight of hand", "roll a ", "roll for", "i rolled", "i got a ", "i got an ", "that's a ", "that is a "]),
];

pub fn tag(text: &str) -> Option<&'static str> {
    let l = format!(" {} ", text.to_lowercase());
    TAGS.iter().find(|(_, keys)| keys.iter().any(|k| l.contains(k))).map(|(t, _)| *t)
}

/// The names (from `names`) spoken in `text`, in order of appearance.
pub fn names_in<'a>(text: &str, names: &'a [String]) -> Vec<&'a str> {
    let l = text.to_lowercase();
    let mut found: Vec<(usize, &str)> = names.iter()
        .filter_map(|n| l.find(&n.to_lowercase()).map(|i| (i, n.as_str())))
        .collect();
    found.sort();
    found.into_iter().map(|(_, n)| n).collect()
}

pub struct Moment<'a> {
    pub line: &'a Line,
    pub tag: &'static str,
    /// Best guess at the character: a label that is one person, else the
    /// first name spoken in the line, else the last name anyone spoke in
    /// the minute before it.
    pub guess: Option<String>,
}

/// `labels` maps a recorder label to a character when that label is one
/// person ("Gloomy=Gloomy"); a merged label stays unmapped and is guessed.
pub fn comb<'a>(lines: &'a [Line], dm: &str, names: &[String], labels: &BTreeMap<String, String>) -> Vec<Moment<'a>> {
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate() {
        let Some(t) = tag(&l.text) else { continue };
        let own = names_in(&l.text, names);
        let is_dm = l.who == dm;
        // A DM line counts when it names someone: "Hiram, that's a 19".
        if is_dm && own.is_empty() { continue; }
        let guess = if is_dm { own.first().map(|s| s.to_string()) } else { labels.get(&l.who).cloned().or_else(|| own.first().map(|s| s.to_string())) }
            .or_else(|| {
                lines[i.saturating_sub(12)..i].iter().rev()
                    .take_while(|p| l.t.saturating_sub(p.t) <= 60)
                    .find_map(|p| names_in(&p.text, names).last().map(|s| s.to_string()))
            });
        out.push(Moment { line: l, tag: t, guess });
    }
    out
}

pub fn report(lines: &[Line], dm: &str, names: &[String], labels: &BTreeMap<String, String>, source: &str) -> String {
    let mut by_label: BTreeMap<&str, usize> = BTreeMap::new();
    for l in lines { *by_label.entry(l.who.as_str()).or_default() += 1; }
    let moments = comb(lines, dm, names, labels);
    let mut md = String::new();
    md.push_str(&format!("# Attribution sheet: {source}\n\n"));
    md.push_str("The recorder labels voices, not people, and merges several players into one label. Every line below announces a roll, a spell, an attack or a check. **Guess** is the character named in or just before the line; fill **Who** where the guess is wrong or blank, then hand this back before the retelling is written.\n\n");
    md.push_str("## Labels\n\n");
    for (who, n) in &by_label {
        let is = if *who == dm { " (DM)".to_string() } else { labels.get(*who).map(|c| format!(" = {c}")).unwrap_or_else(|| " (unmapped: more than one voice?)".into()) };
        md.push_str(&format!("- {who}: {n} lines{is}\n"));
    }
    md.push_str(&format!("\n## Moments ({})\n\n| Time | Label | Tag | Guess | Who | Line |\n|---|---|---|---|---|---|\n", moments.len()));
    for m in &moments {
        let text = m.line.text.replace('|', "\\|");
        let text: String = if text.chars().count() > 140 { text.chars().take(137).collect::<String>() + "..." } else { text };
        md.push_str(&format!("| {} | {} | {} | {} |  | {} |\n", hms(m.line.t), m.line.who, m.tag, m.guess.as_deref().unwrap_or(""), text));
    }
    // Where the fights are: moments per ten minutes.
    let mut blocks: BTreeMap<u32, usize> = BTreeMap::new();
    for m in &moments { *blocks.entry(m.line.t / 600).or_default() += 1; }
    md.push_str("\n## Where the dice were loudest\n\n");
    for (b, n) in &blocks {
        md.push_str(&format!("- {} to {}: {} {}\n", hms(b * 600), hms(b * 600 + 599), "#".repeat((*n).min(40)), n));
    }
    md
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(cmd), Some(path)) = (args.first(), args.get(1)) else {
        eprintln!("usage: transcript comb <session.txt> [--dm LABEL] [--names a,b,c] [--out FILE.md]");
        std::process::exit(2);
    };
    if cmd != "comb" { eprintln!("unknown command {cmd}"); std::process::exit(2); }
    let raw = match std::fs::read_to_string(path) { Ok(r) => r, Err(e) => { eprintln!("{path}: {e}"); std::process::exit(1) } };
    let lines: Vec<Line> = raw.lines().filter_map(parse_line).collect();
    if lines.is_empty() { eprintln!("{path}: no `[h:mm:ss] Name: text` lines found"); std::process::exit(1); }
    let dm = arg(&args, "--dm").unwrap_or_else(|| lines[0].who.clone());
    let names: Vec<String> = arg(&args, "--names").map(|n| n.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let labels: BTreeMap<String, String> = arg(&args, "--labels").map(|n| n.split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()).unwrap_or_default();
    let source = Path::new(path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let md = report(&lines, &dm, &names, &labels, &source);
    match arg(&args, "--out") {
        Some(out) => { if let Err(e) = std::fs::write(&out, &md) { eprintln!("{out}: {e}"); std::process::exit(1) } eprintln!("{} lines, {} moments -> {out}", lines.len(), md.matches("\n| ").count().saturating_sub(1)); }
        None => print!("{md}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamped_line_parses_and_the_rest_do_not() {
        let l = parse_line("[01:41:31] Geoff: Let this be a record.").unwrap();
        assert_eq!((l.t, l.who.as_str(), l.text.as_str()), (6091, "Geoff", "Let this be a record."));
        assert!(parse_line("Session 1").is_none());
        assert!(parse_line("").is_none());
        assert_eq!(hms(6091), "1:41:31");
    }

    #[test]
    fn moments_are_tagged_and_guessed_from_the_names_around_them() {
        let names = vec!["Hiram".to_string(), "Radek".to_string()];
        let lines: Vec<Line> = [
            "[00:00:01] DM: Hiram, give me a medicine check.",
            "[00:00:04] Doomy: I got a 19.",
            "[00:00:06] Doomy: Nice.",
            "[00:00:09] Doomy: I cast eldritch blast at the armor.",
            "[00:00:12] DM: That hits.",
            "[00:00:15] DM: Radek, that's a natural 20.",
        ].iter().filter_map(|s| parse_line(s)).collect();
        let labels: BTreeMap<String, String> = BTreeMap::new();
        let m = comb(&lines, "DM", &names, &labels);
        let rows: Vec<(&str, &str, Option<&str>)> = m.iter().map(|x| (hms(x.line.t).leak() as &str, x.tag, x.guess.as_deref())).collect();
        assert_eq!(rows, vec![
            ("0:00:01", "check", Some("Hiram")),
            ("0:00:04", "check", Some("Hiram")),
            ("0:00:09", "cast", Some("Hiram")),
            ("0:00:15", "crit", Some("Radek")),
        ]);
        let mapped: BTreeMap<String, String> = [("Doomy".to_string(), "Doom".to_string())].into();
        assert_eq!(comb(&lines, "DM", &names, &mapped)[2].guess.as_deref(), Some("Doom"), "a one-person label is the answer");
        let md = report(&lines, "DM", &names, &labels, "test.txt");
        assert!(md.contains("| 0:00:09 | Doomy | cast | Hiram |  | I cast eldritch blast at the armor. |"), "{md}");
        assert!(md.contains("- DM: 3 lines (DM)"));
        assert!(md.contains("- Doomy: 3 lines (unmapped: more than one voice?)"));
    }
}
