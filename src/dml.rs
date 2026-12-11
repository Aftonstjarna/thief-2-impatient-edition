/// Normalizes source DML1 files for Thief: The Dark Project Remastered:
/// 1. Converts line-leading `+Receptron` / `+StimSource` -> `++Receptron` / `++StimSource`.
/// 2. On `dark.gam.dml`: ensures `#script "squirrel"` is present and removes any `ZombieTypes` `T2FZombieRegen` override so native `ZombieRegen` runs.
/// 3. On `30_candles_dark.gam.dml`: ensures `#script "nvscript"` is present after `FINGERPRINT { ... }`.
pub fn ensure_squirrel_directive_lines(lines: &mut Vec<String>) {
    let has_squirrel = lines
        .iter()
        .any(|l| l.trim().eq_ignore_ascii_case("#script \"squirrel\""));
    if !has_squirrel {
        if let Some(pos) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case("DML1"))
        {
            lines.insert(pos + 1, String::new());
            lines.insert(pos + 2, "#script \"squirrel\"".to_string());
        } else {
            lines.insert(0, "#script \"squirrel\"".to_string());
        }
    }
}

pub fn ensure_squirrel_directive(raw: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(raw);
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    ensure_squirrel_directive_lines(&mut lines);
    let mut out = lines.join(eol);
    out.push_str(eol);
    out.into_bytes()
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

    let mut out = lines.join(eol);
    out.push_str(eol);
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_receptron_upgrade_and_dark_gam_dml() {
        let src = b"DML1\r\nObjProp \"ZombieTypes\" \"Scripts\"\r\n{\r\n\t\"Script 0\" \"T2FZombieRegen\"\r\n}\r\n\t+Receptron -10 \"FireStim\"\r\n{\r\n}\r\n++Receptron -20 \"WaterStim\"\r\n";
        let res = String::from_utf8(patch_dml_content("dark.gam.dml", src)).unwrap();
        assert!(res.contains("#script \"squirrel\""));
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
}
