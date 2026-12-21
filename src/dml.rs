use std::collections::HashSet;

/// Normalizes source DML1 files for Thief: The Dark Project Remastered:
/// 1. Converts line-leading `+Receptron` / `+StimSource` -> `++Receptron` / `++StimSource`.
/// 2. On `dark.gam.dml`: ensures `#script "squirrel"` and `#script "t2wheel"` are present and removes any `ZombieTypes` `T2FZombieRegen` override so native `ZombieRegen` runs.
/// 3. On `30_candles_dark.gam.dml`: ensures `#script "nvscript"` is present after `FINGERPRINT { ... }`.
pub fn ensure_script_directives_lines(lines: &mut Vec<String>, modules: &[String]) {
    let mut insert_pos = lines
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case("DML1"))
        .map_or(0, |pos| pos + 1);
    let mut probe = insert_pos;
    while probe < lines.len() {
        let code = lines[probe].split("//").next().unwrap_or("").trim();
        if code.is_empty() {
            probe += 1;
            continue;
        }
        let low = code.to_ascii_lowercase();
        let is_fp = low
            .strip_prefix("fingerprint")
            .or_else(|| low.strip_prefix("!fingerprint"))
            .is_some_and(|rest| {
                rest.is_empty()
                    || rest.starts_with(char::is_whitespace)
                    || rest.starts_with('{')
            });
        if is_fp {
            let mut depth = 0i32;
            let mut saw_open = false;
            let mut end_idx = None;
            for (idx, line) in lines.iter().enumerate().skip(probe) {
                let c = line.split("//").next().unwrap_or("");
                for ch in c.chars() {
                    if ch == '{' {
                        depth += 1;
                        saw_open = true;
                    } else if ch == '}' && saw_open {
                        depth -= 1;
                    }
                }
                if saw_open && depth == 0 {
                    end_idx = Some(idx);
                    break;
                }
            }
            if let Some(end) = end_idx {
                insert_pos = end + 1;
            }
        }
        break;
    }
    let mut inserted_sep = false;

    for module in modules {
        let m = module.trim();
        if m.is_empty() {
            continue;
        }
        let directive = format!("#script \"{}\"", m);
        let already_present = lines
            .iter()
            .any(|l| l.trim().eq_ignore_ascii_case(&directive));
        if already_present {
            continue;
        }
        if insert_pos > 0 && !inserted_sep {
            let need_blank = lines
                .get(insert_pos)
                .is_none_or(|next| !next.trim().is_empty());
            if need_blank {
                lines.insert(insert_pos, String::new());
                insert_pos += 1;
            }
            inserted_sep = true;
        }
        lines.insert(insert_pos, directive);
        insert_pos += 1;
    }
}

pub fn ensure_script_directives(raw: &[u8], modules: &[String]) -> Vec<u8> {
    let text = String::from_utf8_lossy(raw);
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    ensure_script_directives_lines(&mut lines, modules);
    let mut out = lines.join(eol);
    out.push_str(eol);
    out.into_bytes()
}

pub fn ensure_squirrel_directive_lines(lines: &mut Vec<String>) {
    ensure_script_directives_lines(lines, &["squirrel".to_string()]);
}

pub fn ensure_t2wheel_directive_lines(lines: &mut Vec<String>) {
    let directive = "#script \"t2wheel\"";
    if lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case(directive))
    {
        return;
    }
    if let Some(sq_pos) = lines
        .iter()
        .position(|l| l.trim().eq_ignore_ascii_case("#script \"squirrel\""))
    {
        lines.insert(sq_pos + 1, directive.to_string());
    } else {
        ensure_script_directives_lines(lines, &["t2wheel".to_string()]);
    }
}

#[allow(dead_code)]
pub fn ensure_squirrel_directive(raw: &[u8]) -> Vec<u8> {
    ensure_script_directives(raw, &["squirrel".to_string()])
}

/// Extracts `#script "<name>"` module names from unfingerprinted DML patches.
///
/// Fingerprinted patches (containing `FINGERPRINT` or `!FINGERPRINT`) keep their
/// `#script` directives in `Thief1Remastered.exe` `dbmods` loading, so this returns
/// an empty list for them.
pub fn extract_unfingerprinted_dbmod_scripts(raw: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(raw);
    let mut modules = Vec::new();
    let mut seen = HashSet::new();

    for line in text.lines() {
        let code = line.split("//").next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }
        let low = code.to_ascii_lowercase();
        if let Some(rest) = low
            .strip_prefix("fingerprint")
            .or_else(|| low.strip_prefix("!fingerprint"))
        {
            if rest.is_empty()
                || rest.starts_with(char::is_whitespace)
                || rest.starts_with('{')
            {
                return Vec::new();
            }
        }
        if let Some(after) = low.strip_prefix("#script") {
            if after.starts_with(char::is_whitespace) {
                let orig_after = code["#script".len()..].trim();
                if let Some(stripped) = orig_after.strip_prefix('"') {
                    if let Some(end_q) = stripped.find('"') {
                        let name = stripped[..end_q].trim();
                        if !name.is_empty() && seen.insert(name.to_ascii_lowercase()) {
                            modules.push(name.to_string());
                        }
                    }
                }
            }
        }
    }

    modules
}

pub fn patch_dml_content(rel_path_lower: &str, raw: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(raw);
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };

    // 1. Replace single leading `+Receptron` / `+StimSource` with `++Receptron` / `++StimSource`
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            let indent = &line[..line.len() - trimmed.len()];
            if (trimmed.starts_with("+Receptron") && !trimmed.starts_with("++Receptron"))
                || (trimmed.starts_with("+StimSource") && !trimmed.starts_with("++StimSource"))
            {
                format!("{}+{}", indent, trimmed)
            } else {
                line.to_string()
            }
        })
        .collect();

    // 2. Patch dark.gam.dml
    if rel_path_lower == "dark.gam.dml" {
        ensure_squirrel_directive_lines(&mut lines);
        ensure_t2wheel_directive_lines(&mut lines);

        // Remove any T2FZombieRegen override block on ZombieTypes so native ZombieRegen works
        let joined = lines.join(eol);
        if joined.contains("T2FZombieRegen") {
            let mut filtered = Vec::with_capacity(lines.len());
            let mut i = 0;
            while i < lines.len() {
                if lines[i].contains("ObjProp") && lines[i].contains("\"ZombieTypes\"") {
                    let mut j = i + 1;
                    let mut saw_override = false;
                    while j < lines.len() {
                        if lines[j].contains("T2FZombieRegen") {
                            saw_override = true;
                        }
                        if lines[j].trim() == "}" {
                            j += 1;
                            break;
                        }
                        j += 1;
                    }
                    if saw_override {
                        i = j;
                        continue;
                    }
                }
                filtered.push(lines[i].clone());
                i += 1;
            }
            lines = filtered;
        }
    }

    // 3. Patch dbmods/30_candles_dark.gam.dml
    if rel_path_lower.ends_with("30_candles_dark.gam.dml") {
        let has_nv = lines
            .iter()
            .any(|l| l.trim().eq_ignore_ascii_case("#script \"nvscript\""));
        if !has_nv {
            if let Some(fp_idx) = lines
                .iter()
                .position(|l| l.trim().eq_ignore_ascii_case("FINGERPRINT"))
            {
                let mut end_brace = fp_idx + 1;
                while end_brace < lines.len() && lines[end_brace].trim() != "}" {
                    end_brace += 1;
                }
                if end_brace < lines.len() {
                    lines.insert(end_brace + 1, String::new());
                    lines.insert(end_brace + 2, "#script \"nvscript\"".to_string());
                }
            }
        }
    }

    // 4. Strip T2Fix miss1.mis.dml's indexed [N] whistle FrobInert workaround because
    // Thief1Remastered.exe darkdbmod ignores [N] indices, corrupting Basso's Step 0 walk
    // and leaving SignalWhistle (378) permanently FrobInert.
    if rel_path_lower == "miss1.mis.dml" || rel_path_lower.ends_with("/miss1.mis.dml") {
        lines = strip_broken_miss1_whistle_fix(lines);
    }

    let mut out = lines.join(eol);
    out.push_str(eol);
    out.into_bytes()
}

fn is_miss1_whistle_frobinert(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or("").trim();
    let tokens: Vec<&str> = code.split_whitespace().collect();
    tokens.len() == 3
        && tokens[0].eq_ignore_ascii_case("+metaprop")
        && tokens[1] == "378"
        && tokens[2].trim_matches('"').eq_ignore_ascii_case("frobinert")
}

fn is_miss1_basso_conv_header(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or("").trim();
    let tokens: Vec<&str> = code.split_whitespace().collect();
    if tokens.len() < 3 || !tokens[0].eq_ignore_ascii_case("objprop") || tokens[1] != "156" {
        return false;
    }
    let prop = tokens[2].trim_matches('"');
    prop.eq_ignore_ascii_case("ai_converation") || prop.eq_ignore_ascii_case("ai_conversation")
}

/// Removes T2Fix's `+MetaProp 378 "FrobInert"` and bracket-indexed `ObjProp 156 "AI_Converation"` block.
fn strip_broken_miss1_whistle_fix(lines: Vec<String>) -> Vec<String> {
    let mut filtered = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        if is_miss1_whistle_frobinert(&lines[i]) {
            i += 1;
            continue;
        }
        if is_miss1_basso_conv_header(&lines[i]) {
            let mut j = i;
            let mut depth: usize = 0;
            let mut saw_open = false;
            let mut has_indexed_field = false;
            while j < lines.len() {
                let code = lines[j].split("//").next().unwrap_or("");
                if code.contains("\"[") {
                    has_indexed_field = true;
                }
                let opens = code.matches('{').count();
                let closes = code.matches('}').count();
                if opens > 0 {
                    saw_open = true;
                }
                depth = depth.saturating_add(opens).saturating_sub(closes);
                j += 1;
                if saw_open && depth == 0 {
                    break;
                }
                if !saw_open && j > i + 1 {
                    break;
                }
            }
            if saw_open && has_indexed_field {
                i = j;
                continue;
            }
        }
        filtered.push(lines[i].clone());
        i += 1;
    }
    filtered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_receptron_upgrade_and_dark_gam_dml() {
        let src = b"DML1\r\nObjProp \"ZombieTypes\" \"Scripts\"\r\n{\r\n\t\"Script 0\" \"T2FZombieRegen\"\r\n}\r\n\t+Receptron -10 \"FireStim\"\r\n{\r\n}\r\n++Receptron -20 \"WaterStim\"\r\n";
        let res = String::from_utf8(patch_dml_content("dark.gam.dml", src)).unwrap();
        assert!(res.contains("#script \"squirrel\""));
        assert!(res.contains("#script \"t2wheel\""));
        let res_twice = String::from_utf8(patch_dml_content("dark.gam.dml", res.as_bytes())).unwrap();
        assert_eq!(res_twice.matches("#script \"squirrel\"").count(), 1);
        assert_eq!(res_twice.matches("#script \"t2wheel\"").count(), 1);
        assert!(!res.contains("T2FZombieRegen"));
        assert!(res.contains("\t++Receptron -10 \"FireStim\""));
        assert!(res.contains("++Receptron -20 \"WaterStim\""));
        assert!(!res.contains("\n+Receptron"));
    }

    #[test]
    fn test_candles_nvscript_injection() {
        let src = b"DML1\r\nFINGERPRINT\r\n{\r\n\tOBJ_HIST\r\n}\r\n+Receptron -1 \"HeatStim\"\r\n";
        let res = String::from_utf8(patch_dml_content("dbmods/30_candles_dark.gam.dml", src)).unwrap();
        assert!(res.contains("#script \"nvscript\""));
        assert!(res.contains("++Receptron -1 \"HeatStim\""));
    }

    #[test]
    fn test_stimsource_upgrade_and_ensure_squirrel_directive() {
        let src = b"DML1\n\t+StimSource -1 \"FireStim\"\n{\n}\n";
        let patched = String::from_utf8(patch_dml_content("custom.gam.dml", src)).unwrap();
        assert!(patched.contains("\t++StimSource -1 \"FireStim\""));
        let sq = String::from_utf8(ensure_squirrel_directive(patched.as_bytes())).unwrap();
        assert!(sq.contains("#script \"squirrel\""));
    }

    #[test]
    fn test_ensure_script_directives_and_extract_unfingerprinted() {
        let raw = b"DML1\n\n#script \"squirrel\"\nObjProp 1 \"Scripts\"\n{\n}\n";
        let mods = vec![
            "squirrel".to_string(),
            "testmod".to_string(),
            "TESTMOD".to_string(),
        ];
        let once = ensure_script_directives(raw, &mods);
        let once_str = String::from_utf8(once.clone()).unwrap();
        assert_eq!(once_str.matches("#script \"squirrel\"").count(), 1);
        assert_eq!(once_str.matches("#script \"testmod\"").count(), 1);
        assert!(!once_str.contains("TESTMOD"));

        let twice = String::from_utf8(ensure_script_directives(&once, &mods)).unwrap();
        assert_eq!(once_str, twice);

        let unfingerprinted = b"DML1\n// comment\n#script \"testmod\"\n#script \"squirrel\"\n";
        assert_eq!(
            extract_unfingerprinted_dbmod_scripts(unfingerprinted),
            vec!["testmod".to_string(), "squirrel".to_string()]
        );

        let fingerprinted = b"DML1\nFINGERPRINT\n{\n\tOBJ_HIST\n}\n#script \"nvscript\"\n";
        assert!(extract_unfingerprinted_dbmod_scripts(fingerprinted).is_empty());

        let neg_fingerprinted = b"DML1\n!FINGERPRINT\n{\n}\n#script \"nvscript\"\n";
        assert!(extract_unfingerprinted_dbmod_scripts(neg_fingerprinted).is_empty());
    }

    #[test]
    fn test_miss1_dml_strips_broken_indexed_whistle_fix() {
        let src = br#"DML1

//Running Interference

FINGERPRINT
{
	QVAR T2origmis == 1
}

#script "nvscript"
#script "script-t2"

//Fix whistle
+MetaProp 378 "FrobInert"
ObjProp 156 "AI_Converation"//[sic]
{
	"Actor"[11] ActorOne
	"Conversation: Action 5"[1] "Add/Remove Meta-property(Add/Remove,Mprop name,Target Objects)"
	"   Argument 1"[11] Remove
	"   Argument 2"[11] FrobInert
	"   Argument 3"[11] 378
}
//Fix Basso
-Link 75 68 "AIWatchObj"
-Link 75 233 "AIWatchObj"
Create "Marker" "Goal0Trig"
{
	+ObjProp "TrapQVar"
	{
		"" =1:goal_state_0
	}
}
//Fix front gates
+Link 271 270 "ScriptParams"
{
	"" Double
}
//Block frob on secret door
+ObjProp 359 "BlockFrob"
{
	"" true
}
"#;

        let patched = String::from_utf8(patch_dml_content("miss1.mis.dml", src)).unwrap();
        assert!(!patched.contains("FrobInert"));
        assert!(!patched.contains("AI_Converation"));
        assert!(!patched.contains("[11]"));
        assert!(patched.contains("-Link 75 68 \"AIWatchObj\""));
        assert!(patched.contains("Create \"Marker\" \"Goal0Trig\""));
        assert!(patched.contains("+Link 271 270 \"ScriptParams\""));
        assert!(patched.contains("+ObjProp 359 \"BlockFrob\""));
    }

    #[test]
    fn test_ensure_script_directives_inserts_after_fingerprint_block() {
        let src = b"DML1\r\n\r\n//Eavesdropping\r\n\r\nFINGERPRINT\r\n{\r\n\tQVAR T2origmis == 1\r\n}\r\n\r\n#script \"nvscript\"\r\n-MetaProp 1023 \"MatWood\"\r\n";
        let mods = vec!["convict".to_string()];
        let once = ensure_script_directives(src, &mods);
        let once_str = String::from_utf8(once.clone()).unwrap();
        let fp_end = once_str.find('}').expect("closing brace");
        let convict_pos = once_str
            .find("#script \"convict\"")
            .expect("convict directive inserted");
        assert!(convict_pos > fp_end, "must insert #script after FINGERPRINT block");
        assert_eq!(once_str.matches("#script \"convict\"").count(), 1);
        let twice = String::from_utf8(ensure_script_directives(&once, &mods)).unwrap();
        assert_eq!(once_str, twice);
    }
}
