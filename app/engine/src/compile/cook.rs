//! Which of UMVC2's additions apply to the cabinet.
//!
//! UMVC2 marks them "any port" (HOST_PORT) or "Dreamcast data" (HOST_PORT and TARGET_DC). The arcade takes the first kind in the fight's files
//! and, of the second kind, only the blocks that ask ultimate_active() or are for an added fighter. The decompilation's own port blocks stay
//! off, and so do UMVC2's additions that are not the balance: the training recorder, the taunt button, the shop's points.

use super::text::regex;
use regex_lite::Regex;

pub struct Cook {
    not_ours: Regex,
    added: Regex,
    directive: Regex,
}

impl Cook {
    /// With the names of the added fighters.
    pub fn new(fighters: &[String]) -> Self {
        let names = fighters.join("|");
        let added = format!(
            r"fighter_extra|FIGHTER_FIELD|FIGHTER_ROW|host_fighter_|a mod fighter|\bextra_(?:hold|speed|place)\b|TBL_DELAY_INIT|\b(?:{names}|fighter)_\w+|PL_(?:{})",
            names.to_uppercase()
        );
        Self {
            not_ours: regex("training_|pl_taunt_sw|vms_profile|host_opt_on|port_profile"),
            added: regex(&added),
            directive: regex(r"^\s*#\s*(ifdef|ifndef|if|elif|else|endif)\b"),
        }
    }

    /// UMVC2's file with its balance switched on. A block that is also in the decompilation keeps its condition. Of some files only the
    /// blocks with something of `only` are taken.
    pub fn cook(&self, text: &str, base: &str, only: Option<&[&str]>) -> String {
        let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
        for (first, last) in self.blocks(&lines) {
            let condition = lines[first].trim().to_owned();
            let port = condition.contains("HOST_PORT");
            if !port && !condition.contains("TARGET_DC") {
                continue;
            }
            let body = lines[first..=last].join("\n");
            if base.contains(&body) {
                continue;
            }
            let on = match only {
                Some(only) if port || only.iter().any(|name| body.contains(name)) => {
                    only.iter().any(|name| body.contains(name))
                }
                _ => match condition.replace(' ', "").as_str() {
                    "#ifdefHOST_PORT" => !self.not_ours.is_match(&body),
                    "#ifndefHOST_PORT" => false,
                    "#ifdefined(HOST_PORT)&&defined(TARGET_DC)" => {
                        (body.contains("ultimate_active") || self.added.is_match(&body))
                            && !self.not_ours.is_match(&body)
                    }
                    // its own arcade branch: the compiler decides, with neither defined
                    _ => continue,
                },
            };
            lines[first] = format!("#if {}\t/* {} */", u8::from(on), condition.trim_start_matches('#').trim());
        }
        lines.join("\n")
    }

    /// Every conditional's first and last line, the inner ones first.
    fn blocks(&self, lines: &[String]) -> Vec<(usize, usize)> {
        let (mut open, mut out) = (Vec::new(), Vec::new());
        for (number, line) in lines.iter().enumerate() {
            match self.directive.captures(line).map(|found| found.extract::<1>().1[0]) {
                Some("if" | "ifdef" | "ifndef") => open.push(number),
                Some("endif") => out.extend(open.pop().map(|first| (first, number))),
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_for_the_cabinet_is_on() {
        let cook = Cook::new(&["yun".into()]);
        let block = |condition: &str, body: &str| format!("#{condition}\n{body}\n#endif");
        let first = |text: &str, base: &str| cook.cook(text, base, None).lines().next().unwrap().to_owned();
        assert_eq!(first(&block("ifdef HOST_PORT", "damage = 2 ;"), ""), "#if 1\t/* ifdef HOST_PORT */");
        assert_eq!(first(&block("ifdef HOST_PORT", "training_record() ;"), ""), "#if 0\t/* ifdef HOST_PORT */");
        let own = block("ifdef HOST_PORT", "damage = 2 ;");
        assert_eq!(first(&own, &own), "#ifdef HOST_PORT");
        let disc = "if defined( HOST_PORT ) && defined( TARGET_DC )";
        assert!(first(&block(disc, "x = 1 ;"), "").starts_with("#if 0"));
        assert!(first(&block(disc, "yun_rule( x ) ;"), "").starts_with("#if 1"));
        assert_eq!(first(&block("ifdef TARGET_DC", "x = 1 ;"), ""), "#ifdef TARGET_DC");
    }
}
