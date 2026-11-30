use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Structured data for a single day of DOFUS Touch Almanax
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlmanaxDay {
    pub date: String,          // e.g. "2026-11-17"
    pub day_offset: i32,       // 0 for today, 1 for tomorrow, etc.
    pub day_label: String,     // e.g. "Aujourd'hui (17 Nov.)" or "Demain (18 Nov.)"
    pub meryde_name: String,   // e.g. "Messikriss"
    pub meryde_desc: String,   // e.g. "Messikriss est le Méryde de la conservation..."
    pub bonus_title: String,   // e.g. "Gibier abondant"
    pub bonus_desc: String,    // e.g. "Les quantités de viande récupérées par les Chasseurs..."
    pub quest_name: String,    // e.g. "Offrande à Messikriss"
    pub item_name: String,     // e.g. "Chair de Mansot"
    pub item_quantity: u32,    // e.g. 1
    pub item_icon_url: String, // e.g. "https://static.ankama.com/dofus-touch/www/game/items/200/63381.w75h75.png"
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Classifies Almanax bonus title and description into profession / category tags.
pub fn extract_almanax_tags(bonus_title: &str, bonus_desc: &str) -> Vec<String> {
    let hay = format!("{} {}", bonus_title, bonus_desc).to_lowercase();
    let mut tags = Vec::new();
    let rules: &[(&str, &[&str])] = &[
        ("Alchimiste", &["alchimist", "potion", "plante", "cueillette"]),
        ("Bûcheron", &["bûcheron", "bucheron", "bois", "arbre"]),
        ("Chasseur", &["chasseur", "viande", "gibier"]),
        ("Mineur", &["mineur", "minerai", "alliage"]),
        ("Paysan", &["paysan", "céréale", "cereale", "farine", "fauche"]),
        ("Pêcheur", &["pêcheur", "pecheur", "poisson", "pêche", "peche"]),
        ("Forgeron", &["forgeron", "forge"]),
        ("Sculpteur", &["sculpteur", "sculpte"]),
        ("Tailleur", &["tailleur", "cape", "coiffe", "tissu"]),
        ("Cordonnier", &["cordonnier", "botte", "ceinture", "cuir"]),
        ("Bijoutier", &["bijoutier", "anneau", "amulette", "bijou"]),
        ("Bricoleur", &["bricoleur", "clé", "clef", "idole", "trophée", "trophee"]),
        ("XP", &["xp", "expérience", "experience", "sagesse"]),
        ("Drop", &["drop", "butin", "prospection"]),
        ("Économie", &["économie", "economie", "économiser", "economiser", "ingrédient", "ingredient", "rembours"]),
    ];
    for &(label, patterns) in rules {
        if patterns.iter().any(|p| hay.contains(p)) {
            tags.push(label.to_string());
        }
    }
    tags
}

/// Parse a DOFUS Touch Almanax HTML page into structured data
pub fn parse_touch_almanax_html(html: &str, date_str: &str, offset: i32) -> Result<AlmanaxDay> {
    // 1. Extract daily Méryde name and description from #almanax_boss_desc
    let mut meryde_name = "Méryde".to_string();
    let mut meryde_desc = String::new();

    if let Some(boss_start) = html.find("id=\"almanax_boss_desc\"") {
        let boss_slice = &html[boss_start..];
        if let Some(end_div) = boss_slice.find("</div>") {
            let boss_block = &boss_slice[..end_div];
            
            if let Some(title_start) = boss_block.find("class=\"title\">") {
                let after_title = &boss_block[title_start + "class=\"title\">".len()..];
                if let Some(title_end) = after_title.find('<') {
                    let raw_title = after_title[..title_end].trim();
                    if !raw_title.is_empty() {
                        meryde_name = raw_title.to_string();
                    }
                }
            }

            // Extract description: remove <span class="title">...</span> and strip HTML tags
            let desc_stripped = if let Some(first_tag_close) = boss_block.find("</span>") {
                &boss_block[first_tag_close + "</span>".len()..]
            } else {
                boss_block
            };

            meryde_desc = clean_html_text(desc_stripped);
        }
    }

    // 2. Locate DOFUS Touch achievement block
    // ankama page has: <h4>Bonus et Quêtes DOFUS Touch</h4>
    let touch_marker = "Bonus et Quêtes DOFUS Touch";
    let touch_idx = html.find(touch_marker)
        .context("Bloc DOFUS Touch non trouvé sur la page Almanax")?;

    let touch_part = &html[touch_idx..];
    let end_part = touch_part
        .find("<div class=\"bot\"></div>")
        .unwrap_or_else(|| touch_part.floor_char_boundary(4000));
    let touch_block = &touch_part[..end_part];

    // 3. Extract bonus title: "Bonus : <Title>"
    let mut bonus_title = "Bonus spécial".to_string();
    if let Some(bonus_pos) = touch_block.find("Bonus :") {
        let after_bonus = &touch_block[bonus_pos + "Bonus :".len()..];
        if let Some(end_line) = after_bonus.find('<') {
            let b_title = decode_html_entities(after_bonus[..end_line].trim());
            if !b_title.is_empty() {
                bonus_title = b_title;
            }
        }
    }

    // 4. Extract bonus detail: inside <div class="more"> ... <div class="more-infos">
    let mut bonus_desc = String::new();
    if let Some(more_pos) = touch_block.find("<div class=\"more\">") {
        let after_more = &touch_block[more_pos + "<div class=\"more\">".len()..];
        let end_more = after_more.find("<div class=\"more-infos\">")
            .unwrap_or(after_more.find("</div>").unwrap_or(after_more.len()));
        bonus_desc = clean_html_text(&after_more[..end_more]);
    }

    // 5. Extract quest name: <p>Quête : Offrande à ...</p>
    let mut quest_name = format!("Offrande à {}", meryde_name);
    if let Some(quest_pos) = touch_block.find("Quête :") {
        let after_quest = &touch_block[quest_pos + "Quête :".len()..];
        if let Some(end_p) = after_quest.find('<') {
            let q_name = decode_html_entities(after_quest[..end_p].trim());
            if !q_name.is_empty() {
                quest_name = format!("Quête : {}", q_name);
            }
        }
    }

    // 6. Extract item image sprite: <img src="https://static.ankama.com/..." />
    let mut item_icon_url = String::new();
    if let Some(img_pos) = touch_block.find("<img src=\"") {
        let after_img = &touch_block[img_pos + "<img src=\"".len()..];
        if let Some(end_quote) = after_img.find('"') {
            let candidate = after_img[..end_quote].trim();
            if candidate.starts_with("https://") {
                item_icon_url = candidate.to_string();
            }
        }
    }

    // 7. Extract offering: "Récupérer X Item et rapporter l'offrande"
    let mut item_quantity = 1u32;
    let mut item_name = "Ressource".to_string();

    if let Some(recup_pos) = touch_block.find("Récupérer ") {
        let after_recup = &touch_block[recup_pos + "Récupérer ".len()..];
        if let Some(et_pos) = after_recup.find(" et rapporter") {
            let offering_raw = decode_html_entities(after_recup[..et_pos].trim());
            // offering_raw is e.g. "1 Chair de Mansot" or "20 Avoine"
            let mut parts = offering_raw.splitn(2, ' ');
            if let Some(qty_str) = parts.next() {
                if let Ok(q) = qty_str.parse::<u32>() {
                    item_quantity = q;
                    if let Some(name_str) = parts.next() {
                        item_name = name_str.trim().to_string();
                    }
                } else {
                    item_name = offering_raw;
                }
            }
        }
    }

    // Format day label with exact date in French
    let day_label = format_day_label_with_date(offset, date_str);
    let meryde_decoded = decode_html_entities(&meryde_name);
    let tags = extract_almanax_tags(&bonus_title, &bonus_desc);

    Ok(AlmanaxDay {
        date: date_str.to_string(),
        day_offset: offset,
        day_label,
        meryde_name: meryde_decoded,
        meryde_desc,
        bonus_title,
        bonus_desc,
        quest_name,
        item_name,
        item_quantity,
        item_icon_url,
        tags,
    })
}

pub fn format_short_date_fr(date_str: &str) -> Option<String> {
    if !is_valid_almanax_date(date_str) {
        return None;
    }
    let month: usize = date_str[5..7].parse().ok()?;
    let day_num: u32 = date_str[8..10].parse().ok()?;
    const MONTHS_FR: [&str; 12] = [
        "Janv.", "Févr.", "Mars", "Avr.", "Mai", "Juin",
        "Juil.", "Août", "Sept.", "Oct.", "Nov.", "Déc.",
    ];
    let month_name = MONTHS_FR.get(month.checked_sub(1)?)?;
    Some(format!("{} {}", day_num, month_name))
}

pub fn format_day_label_with_date(offset: i32, date_str: &str) -> String {
    let short_date = format_short_date_fr(date_str);
    match offset {
        0 => "Aujourd'hui".to_string(),
        1 => match short_date {
            Some(d) => format!("Demain · {}", d),
            None => "Demain".to_string(),
        },
        _ => short_date.unwrap_or_else(|| date_str.to_string()),
    }
}

pub fn format_day_label(offset: i32) -> String {
    match offset {
        0 => "Aujourd'hui".to_string(),
        1 => "Demain".to_string(),
        n => format!("J+{}", n),
    }
}

/// Reconstructs upcoming Almanax days from an earlier cached list when offline.
pub fn reconstruct_cached_almanax(
    cached_days: &[AlmanaxDay],
    target_dates: &[String],
) -> Option<Vec<AlmanaxDay>> {
    let mut out = Vec::new();
    for (idx, d_str) in target_dates.iter().enumerate() {
        if let Some(found) = cached_days.iter().find(|d| &d.date == d_str) {
            let mut cloned = found.clone();
            cloned.day_offset = idx as i32;
            cloned.day_label = format_day_label_with_date(idx as i32, d_str);
            out.push(cloned);
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Decodes common named and numeric HTML entities found in French Krosmoz Almanax pages.
pub fn decode_html_entities(raw: &str) -> String {
    let named = raw
        .replace("&rsquo;", "’")
        .replace("&lsquo;", "‘")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&ldquo;", "« ")
        .replace("&rdquo;", " »")
        .replace("&laquo;", "«")
        .replace("&raquo;", "»")
        .replace("&hellip;", "…")
        .replace("&ndash;", "–")
        .replace("&mdash;", "-")
        .replace("&oelig;", "œ")
        .replace("&OElig;", "Œ")
        .replace("&nbsp;", " ")
        .replace("&eacute;", "é")
        .replace("&egrave;", "è")
        .replace("&ecirc;", "ê")
        .replace("&agrave;", "à")
        .replace("&acirc;", "â")
        .replace("&ocirc;", "ô")
        .replace("&ucirc;", "û")
        .replace("&ugrave;", "ù")
        .replace("&icirc;", "î")
        .replace("&iuml;", "ï")
        .replace("&euml;", "ë")
        .replace("&ouml;", "ö")
        .replace("&uuml;", "ü")
        .replace("&ccedil;", "ç")
        .replace("&Eacute;", "É")
        .replace("&Agrave;", "À");

    let mut out = String::with_capacity(named.len());
    let mut rest = named.as_str();
    while let Some(amp_idx) = rest.find("&#") {
        out.push_str(&rest[..amp_idx]);
        let after = &rest[amp_idx + 2..];
        if let Some(semi_idx) = after.find(';')
            && semi_idx > 0
            && semi_idx <= 10
        {
            let code_str = &after[..semi_idx];
            let parsed = if let Some(hex) = code_str.strip_prefix('x').or_else(|| code_str.strip_prefix('X')) {
                u32::from_str_radix(hex, 16).ok()
            } else {
                code_str.parse::<u32>().ok()
            };
            if let Some(ch) = parsed.and_then(char::from_u32) {
                out.push(ch);
                rest = &after[semi_idx + 1..];
                continue;
            }
        }
        out.push_str("&#");
        rest = after;
    }
    out.push_str(rest);
    out.replace("&amp;", "&")
}

fn civil_from_days(z_in: i64) -> (i64, u32, u32) {
    let z = z_in + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    (y, m as u32, d as u32)
}

fn days_from_civil(y_in: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y_in - 1 } else { y_in };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m64 = m as u64;
    let doy = (153 * (if m64 > 2 { m64 - 3 } else { m64 + 9 }) + 2) / 5 + (d as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

/// Returns Europe/Paris UTC offset in seconds (CET UTC+1 or CEST UTC+2 during EU DST).
/// EU DST starts on the last Sunday of March at 01:00 UTC and ends on the last Sunday of October at 01:00 UTC.
pub fn paris_offset_seconds_at(unix_utc_secs: u64) -> u64 {
    let days = (unix_utc_secs / 86_400) as i64;
    let (year, _, _) = civil_from_days(days);
    let last_sunday_utc_01 = |month: u32| -> u64 {
        let day31 = days_from_civil(year, month, 31);
        // 1970-01-01 (day 0) was a Thursday (4); Sunday is 0 mod 7
        let weekday = (day31 + 4).rem_euclid(7);
        let last_sun_days = day31 - weekday;
        (last_sun_days as u64) * 86_400 + 3_600
    };
    let dst_start = last_sunday_utc_01(3);
    let dst_end = last_sunday_utc_01(10);
    if unix_utc_secs >= dst_start && unix_utc_secs < dst_end {
        7_200
    } else {
        3_600
    }
}

/// Converts a UNIX UTC timestamp into YYYY-MM-DD in Europe/Paris timezone.
pub fn paris_date_from_unix_utc(unix_utc_secs: u64) -> String {
    let paris_secs = unix_utc_secs + paris_offset_seconds_at(unix_utc_secs);
    let (y, m, d) = civil_from_days((paris_secs / 86_400) as i64);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

/// Strips HTML tags, decodes entities, and normalizes whitespace
fn clean_html_text(raw: &str) -> String {
    let mut result = String::with_capacity(raw.len());
    let mut inside_tag = false;

    for c in raw.chars() {
        if c == '<' {
            inside_tag = true;
            result.push(' ');
        } else if c == '>' {
            inside_tag = false;
        } else if !inside_tag {
            result.push(c);
        }
    }

    let decoded = decode_html_entities(&result);
    decoded
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

pub fn is_valid_almanax_date(date_str: &str) -> bool {
    let b = date_str.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, &c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Fetch a single date's HTML using Windows native curl.exe with standard User-Agent
pub fn fetch_day_html(date_str: &str) -> Result<String> {
    if !is_valid_almanax_date(date_str) {
        anyhow::bail!("Format de date Almanax invalide: {}", date_str);
    }
    let url = format!("https://www.krosmoz.com/fr/almanax/{}?game=dofustouch", date_str);

    let curl_path = std::env::var("SystemRoot")
        .map(|root| std::path::PathBuf::from(root).join("System32").join("curl.exe"))
        .ok()
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("curl.exe"));

    let output = Command::new(curl_path)
        .args([
            "-s",
            "-L",
            "--max-time",
            "10",
            "--proto",
            "=https",
            "-A",
            USER_AGENT,
            &url,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .with_context(|| format!("Échec d'exécution de curl.exe pour l'Almanax ({})", date_str))?;

    if !output.status.success() {
        anyhow::bail!("curl.exe a retourné un code d'erreur {:?}", output.status.code());
    }

    let html = String::from_utf8_lossy(&output.stdout).to_string();
    if html.is_empty() {
        anyhow::bail!("Réponse HTML vide reçue pour l'Almanax ({})", date_str);
    }

    Ok(html)
}

/// Fetch and parse a single day asynchronously using Windows curl.exe
pub async fn fetch_day_html_async(date_str: &str) -> Result<String> {
    if !is_valid_almanax_date(date_str) {
        anyhow::bail!("Format de date Almanax invalide: {}", date_str);
    }
    let url = format!("https://www.krosmoz.com/fr/almanax/{}?game=dofustouch", date_str);

    let curl_path = std::env::var("SystemRoot")
        .map(|root| std::path::PathBuf::from(root).join("System32").join("curl.exe"))
        .ok()
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("curl.exe"));

    let mut cmd = tokio::process::Command::new(curl_path);
    cmd.args([
        "-s",
        "-f",
        "-L",
        "--max-time",
        "10",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "-A",
        USER_AGENT,
        &url,
    ])
    .stdin(std::process::Stdio::null())
    .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = tokio::time::timeout(
        std::time::Duration::from_secs(12),
        cmd.output(),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Délai dépassé pour l'Almanax ({})", date_str))?
    .with_context(|| format!("Échec d'exécution de curl.exe pour l'Almanax ({})", date_str))?;

    if !output.status.success() {
        anyhow::bail!("curl.exe a retourné un code d'erreur {:?}", output.status.code());
    }

    let html = String::from_utf8_lossy(&output.stdout).to_string();
    if html.is_empty() {
        anyhow::bail!("Réponse HTML vide reçue pour l'Almanax ({})", date_str);
    }

    Ok(html)
}

/// Async bounded-concurrency Almanax fetcher (replaces blocking std::thread::scope pool)
pub async fn fetch_almanax_days_async(dates: &[String]) -> Result<Vec<AlmanaxDay>> {
    if dates.is_empty() {
        anyhow::bail!("Impossible de récupérer les données Almanax (aucune date valide).");
    }

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
    let mut join_set = tokio::task::JoinSet::new();
    for (offset, date_str) in dates.iter().cloned().enumerate() {
        let permit_sem = sem.clone();
        join_set.spawn(async move {
            let Ok(_permit) = permit_sem.acquire_owned().await else {
                return None;
            };
            match fetch_day_html_async(&date_str).await {
                Ok(html) => match parse_touch_almanax_html(&html, &date_str, offset as i32) {
                    Ok(day) => Some((offset, day)),
                    Err(e) => {
                        eprintln!("[Almanax] Erreur parsing date {}: {}", date_str, e);
                        None
                    }
                },
                Err(e) => {
                    eprintln!("[Almanax] Erreur téléchargement date {}: {}", date_str, e);
                    None
                }
            }
        });
    }

    let mut pairs = Vec::with_capacity(dates.len());
    while let Some(res) = join_set.join_next().await {
        if let Ok(Some(pair)) = res {
            pairs.push(pair);
        }
    }

    if pairs.is_empty() {
        anyhow::bail!("Impossible de récupérer les données Almanax (aucune date valide).");
    }
    pairs.sort_by_key(|(idx, _)| *idx);
    Ok(pairs.into_iter().map(|(_, day)| day).collect())
}

/// Fetch and parse multiple days concurrently using a bounded worker pool (up to 6 threads)
pub fn fetch_almanax_days(dates: &[String]) -> Result<Vec<AlmanaxDay>> {
    if dates.is_empty() {
        anyhow::bail!("Impossible de récupérer les données Almanax (aucune date valide).");
    }

    let next_idx = std::sync::atomic::AtomicUsize::new(0);
    let collected: std::sync::Mutex<Vec<(usize, AlmanaxDay)>> =
        std::sync::Mutex::new(Vec::with_capacity(dates.len()));
    let workers = dates.len().clamp(1, 6);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let offset = next_idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(date_str) = dates.get(offset) else {
                        break;
                    };
                    match fetch_day_html(date_str) {
                        Ok(html) => match parse_touch_almanax_html(&html, date_str, offset as i32) {
                            Ok(day) => {
                                collected
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .push((offset, day));
                            }
                            Err(e) => {
                                eprintln!("[Almanax] Erreur parsing date {}: {}", date_str, e);
                            }
                        },
                        Err(e) => {
                            eprintln!("[Almanax] Erreur téléchargement date {}: {}", date_str, e);
                        }
                    }
                }
            });
        }
    });

    let mut pairs = collected.into_inner().unwrap_or_else(|p| p.into_inner());
    if pairs.is_empty() {
        anyhow::bail!("Impossible de récupérer les données Almanax (aucune date valide).");
    }
    pairs.sort_by_key(|(idx, _)| *idx);
    Ok(pairs.into_iter().map(|(_, day)| day).collect())
}
