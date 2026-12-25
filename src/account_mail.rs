//! Account emails: texts, layout and sending.

use crate::*;

pub(crate) fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(crate) fn site_origin() -> String {
    if let Ok(url) = std::env::var("PUBLIC_SITE_URL") {
        let trimmed = url.trim().trim_end_matches('/');
        if !trimmed.is_empty() && !trimmed.contains("localhost") {
            return trimmed.to_owned();
        }
    }
    if let Ok(host) = std::env::var("SITE_ADDRESS") {
        let host = host.trim();
        if !host.is_empty() && host != "localhost" && host != "127.0.0.1" {
            return format!("https://{}", host.trim_end_matches('/'));
        }
    }
    "https://oasisaero.ru".to_owned()
}

pub(crate) fn parse_sender_mailbox(raw: &str) -> Result<lettre::message::Mailbox, StatusCode> {
    let mut mailbox: lettre::message::Mailbox = raw.trim().parse().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if mailbox.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
        mailbox.name = Some("Oasis Aero".to_owned());
    }
    Ok(mailbox)
}

/// Dark Aero for mail apps that support it. The inline styles below are the light theme,
/// so an app that drops this block still shows a complete letter.
pub(crate) const MAIL_DARK_CSS: &str = "@media (prefers-color-scheme: dark) {\
    .m-page { background: #14435c !important; }\
    .m-sky { background: #14435c linear-gradient(#050d17, #0d2c44 70%, #14435c) !important; }\
    .m-window { background: #172b3a !important; border-color: #050d14 !important; }\
    .m-bar { background: #2b4353 linear-gradient(#4f6877, #385061 48%, #273d4d 51%, #334a5a) !important; border-color: #0a1924 !important; }\
    .m-foot { background: #1f3645 !important; border-color: #0a1924 !important; }\
    .m-well { background: #0c1b27 !important; border-color: #3f5a6c !important; }\
    .m-text { color: #e4f4fb !important; }\
    .m-muted { color: #a6c3d2 !important; }\
    .m-link { color: #86d7fb !important; }\
    }";

/// One Oasis Aero window on the desktop sky. Tables and inline styles because mail apps
/// ignore most modern CSS; every gradient follows a plain colour for those without them.
pub(crate) fn wrap_account_html_for(
    locale: &str,
    heading: &str,
    paragraphs: &[String],
    highlight: Option<&str>,
    action: Option<(&str, &str)>,
) -> String {
    let lang_attr = if locale == "en" { "en" } else { "ru" };
    let origin = escape_html(&site_origin());
    let heading_esc = escape_html(heading);
    let preview = escape_html(paragraphs.first().map(String::as_str).unwrap_or_default());
    let paragraph = |text: &String, class: &str, style: &str| {
        format!("<p class=\"{class}\" style=\"margin:0 0 12px;line-height:1.55;{style}\">{}</p>", escape_html(text))
    };
    let has_focus = highlight.is_some() || action.is_some();
    let mut body_parts = String::new();
    for (index, text) in paragraphs.iter().enumerate() {
        // With a code or a button, the first paragraph says what to do and the rest is small print.
        if has_focus && index > 0 {
            body_parts.push_str(&paragraph(text, "m-muted", "font-size:13px;color:#355467;"));
            continue;
        }
        body_parts.push_str(&paragraph(text, "m-text", "font-size:15px;color:#173c50;"));
        if let Some(code) = highlight {
            body_parts.push_str(&format!(
                "<table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" style=\"margin:18px 0 20px;\"><tr>\
                 <td class=\"m-well\" align=\"center\" style=\"padding:16px 12px;border:1px solid #9db2c0;border-radius:6px;background:#ffffff;box-shadow:inset 0 2px 5px rgba(18,52,74,.22);\">\
                 <span class=\"m-link\" style=\"font-family:Consolas,Menlo,monospace;font-size:34px;line-height:1.2;font-weight:700;letter-spacing:6px;color:#09658f;\">{}</span>\
                 </td></tr></table>",
                escape_html(code)
            ));
        }
        if let Some((label, url)) = action {
            let url_esc = escape_html(url);
            let label_esc = escape_html(label);
            body_parts.push_str(&format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" style=\"margin:18px 0 10px;\"><tr>\
                 <td align=\"center\" bgcolor=\"#1b729f\" style=\"border:1px solid #0a4a71;border-radius:6px;background:#1b729f linear-gradient(#5aa8d0,#2375a4 26%,#1b729f 49%,#075d8f 51%,#0f6b9d 76%,#3a9ccb);\">\
                 <a href=\"{url_esc}\" style=\"display:inline-block;padding:12px 24px;font-size:15px;font-weight:700;color:#ffffff;text-decoration:none;text-shadow:0 1px 1px rgba(0,30,55,.5);\">{label_esc}</a>\
                 </td></tr></table>\
                 <p style=\"margin:0 0 20px;font-size:12px;line-height:1.5;word-break:break-all;\"><a class=\"m-link\" href=\"{url_esc}\" style=\"color:#09658f;\">{url_esc}</a></p>"
            ));
        }
    }
    let lights: String = [("#ff6b5e", "#c23a2e"), ("#ffc23d", "#b97d10"), ("#5fc94f", "#2f8a26")]
        .iter()
        .map(|(fill, edge)| {
            format!(
                "<span style=\"display:inline-block;width:12px;height:12px;margin-right:6px;border:1px solid {edge};border-radius:50%;\
                 background:{fill} radial-gradient(circle at 50% 20%,rgba(255,255,255,.85),rgba(255,255,255,0) 55%);\"></span>"
            )
        })
        .collect();
    format!(
        "<!DOCTYPE html><html lang=\"{lang_attr}\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"color-scheme\" content=\"light dark\"><meta name=\"supported-color-schemes\" content=\"light dark\">\
         <title>{heading_esc}</title><style>{MAIL_DARK_CSS}</style></head>\
         <body class=\"m-page\" style=\"margin:0;padding:0;background:#a9dcf2;\">\
         <div style=\"display:none;max-height:0;overflow:hidden;\">{preview}</div>\
         <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\"><tr>\
         <td class=\"m-sky\" align=\"center\" bgcolor=\"#a9dcf2\" style=\"padding:32px 12px 40px;background:#a9dcf2 linear-gradient(#1563ad,#4fa6dc 65%,#a9dcf2);font-family:'Open Sans','Segoe UI',Arial,sans-serif;\">\
         <table role=\"presentation\" class=\"m-window\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\" bgcolor=\"#e6eef3\" \
         style=\"max-width:540px;border:1px solid #6f8b9d;border-radius:10px;border-collapse:separate;overflow:hidden;background:#eef4f8;box-shadow:0 14px 34px rgba(5,30,55,.38);text-align:left;\">\
         <tr><td class=\"m-bar\" bgcolor=\"#dce7ee\" style=\"padding:9px 14px;border-bottom:1px solid #7f9aab;border-radius:9px 9px 0 0;background:#dce7ee linear-gradient(#f8fcfe,#dce7ee 50%,#cbdae4);\">\
         <table role=\"presentation\" width=\"100%\" cellpadding=\"0\" cellspacing=\"0\"><tr>\
         <td width=\"64\" style=\"font-size:0;line-height:0;white-space:nowrap;\">{lights}</td>\
         <td class=\"m-text\" align=\"center\" style=\"font-size:14px;font-weight:700;color:#173c50;\">\
         <img src=\"{origin}/mail-logo.png\" width=\"22\" height=\"22\" alt=\"\" style=\"vertical-align:middle;border:0;margin-right:7px;\">\
         <span style=\"vertical-align:middle;\">Oasis <span class=\"m-link\" style=\"color:#09658f;\">Aero</span></span></td>\
         <td width=\"64\"></td></tr></table></td></tr>\
         <tr><td style=\"padding:26px 26px 16px;\">\
         <h1 class=\"m-text\" style=\"margin:0 0 14px;font-size:21px;line-height:1.3;font-weight:700;color:#173c50;\">{heading_esc}</h1>\
         {body_parts}</td></tr>\
         <tr><td class=\"m-foot\" align=\"center\" bgcolor=\"#dce7ee\" style=\"padding:10px 16px;border-top:1px solid #b3c5d1;border-radius:0 0 9px 9px;background:#dce7ee;font-size:12px;\">\
         <a class=\"m-link\" href=\"{origin}\" style=\"color:#09658f;text-decoration:none;\">{origin}</a></td></tr>\
         </table></td></tr></table></body></html>"
    )
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn wrap_account_html(
    heading: &str,
    paragraphs: &[String],
    highlight: Option<&str>,
    action: Option<(&str, &str)>,
) -> String {
    wrap_account_html_for("en", heading, paragraphs, highlight, action)
}

pub(crate) fn mail_registration(locale: &str, code: &str) -> (String, String, String) {
    let loc = normalize_locale(Some(locale));
    if loc == "en" {
        let subject = "Oasis Aero - Registration verification code".to_owned();
        let text = format!(
            "Your Oasis Aero registration verification code is: {code}\n\n\
             Enter this six-digit code in the registration window on {}. \
             It expires in 15 minutes and can be used once.\n\n\
             If you did not request a registration on Oasis Aero, you can safely ignore this message.",
            site_origin()
        );
        let html = wrap_account_html_for(
            "en",
            "Registration verification code",
            &[
                "Enter the six-digit code below in the Oasis Aero registration window to confirm your email address.".to_owned(),
                "This code expires in 15 minutes and can be used once. Only the newest code stays valid.".to_owned(),
                "If you did not request this registration, you can safely ignore this message.".to_owned(),
            ],
            Some(code),
            None,
        );
        (subject, text, html)
    } else {
        let subject = "Oasis Aero — Код подтверждения регистрации".to_owned();
        let text = format!(
            "Ваш код подтверждения регистрации на Oasis Aero: {code}\n\n\
             Введите этот 6-значный код в окне регистрации на {}. \
             Код действует 15 минут и может быть использован один раз.\n\n\
             Если вы не регистрировались на Oasis Aero, просто проигнорируйте это письмо.",
            site_origin()
        );
        let html = wrap_account_html_for(
            "ru",
            "Код подтверждения регистрации",
            &[
                "Введите 6-значный код ниже в окне регистрации Oasis Aero, чтобы подтвердить адрес электронной почты.".to_owned(),
                "Код действует 15 минут и подходит для одного использования. Актуален только последний отправленный код.".to_owned(),
                "Если вы не запрашивали регистрацию, просто проигнорируйте это письмо.".to_owned(),
            ],
            Some(code),
            None,
        );
        (subject, text, html)
    }
}

pub(crate) fn mail_recovery(locale: &str, code: &str) -> (String, String, String) {
    let loc = normalize_locale(Some(locale));
    if loc == "en" {
        let subject = "Oasis Aero - Account recovery code".to_owned();
        let text = format!(
            "Your Oasis Aero account recovery code is: {code}\n\n\
             Enter this six-digit code on {} to sign in to your account and optionally set a new password. \
             It expires in 15 minutes and can be used once.\n\n\
             If you did not request a password reset on Oasis Aero, you can safely ignore this message.",
            site_origin()
        );
        let html = wrap_account_html_for(
            "en",
            "Account recovery code",
            &[
                "Enter the six-digit code below on Oasis Aero to sign in to your account and set a new password.".to_owned(),
                "This code expires in 15 minutes and can be used once. Only the newest code stays valid.".to_owned(),
                "If you did not request this recovery code, you can safely ignore this message.".to_owned(),
            ],
            Some(code),
            None,
        );
        (subject, text, html)
    } else {
        let subject = "Oasis Aero — Код восстановления доступа".to_owned();
        let text = format!(
            "Ваш код восстановления доступа Oasis Aero: {code}\n\n\
             Введите этот 6-значный код на {}, чтобы войти в аккаунт и при желании задать новый пароль. \
             Код действует 15 минут и может быть использован один раз.\n\n\
             Если вы не запрашивали восстановление пароля на Oasis Aero, просто проигнорируйте это письмо.",
            site_origin()
        );
        let html = wrap_account_html_for(
            "ru",
            "Код восстановления доступа",
            &[
                "Введите 6-значный код ниже на сайте Oasis Aero, чтобы войти в аккаунт и задать новый пароль.".to_owned(),
                "Код действует 15 минут и подходит для одного использования. Актуален только последний отправленный код.".to_owned(),
                "Если вы не запрашивали восстановление пароля, просто проигнорируйте это письмо.".to_owned(),
            ],
            Some(code),
            None,
        );
        (subject, text, html)
    }
}

pub(crate) fn mail_mc_password_reset(locale: &str, username: &str, code: &str) -> (String, String, String) {
    let loc = normalize_locale(Some(locale));
    if loc == "en" {
        let subject = format!("Oasis Aero - Minecraft password reset code for {username}");
        let text = format!(
            "You requested a Minecraft password reset for {username} on Oasis Aero.\n\n\
             Verification code: {code}\n\n\
             This code expires in 15 minutes and can be used once. After confirmation, your current in-game password will be cleared so you can set a new one with /register the next time you join.\n\n\
             If you did not request this, change your website password immediately."
        );
        let html = wrap_account_html_for(
            "en",
            "Minecraft password reset code",
            &[
                format!("Enter the 6-digit code below on Oasis Aero to reset the in-game password for {username}."),
                "This code expires in 15 minutes and works once. After confirmation, you will be asked to set a new password with /register the next time you join.".to_owned(),
                "If you did not request this, change your website password immediately.".to_owned(),
            ],
            Some(code),
            None,
        );
        (subject, text, html)
    } else {
        let subject = format!("Oasis Aero — Код сброса пароля Minecraft для {username}");
        let text = format!(
            "Вы запросили сброс игрового пароля Minecraft для аккаунта {username} на Oasis Aero.\n\n\
             Код подтверждения: {code}\n\n\
             Код действует 15 минут и подходит для одного использования. После подтверждения старый пароль в игре будет сброшен, и при следующем заходе вы сможете задать новый через /register.\n\n\
             Если это были не вы, срочно смените пароль от сайта."
        );
        let html = wrap_account_html_for(
            "ru",
            "Код сброса пароля Minecraft",
            &[
                format!("Введите 6-значный код ниже на сайте Oasis Aero, чтобы сбросить игровой пароль для аккаунта {username}."),
                "Код действует 15 минут и работает один раз. После подтверждения при следующем заходе в игру введите новый пароль командой /register.".to_owned(),
                "Если вы не запрашивали сброс пароля, срочно смените пароль от сайта.".to_owned(),
            ],
            Some(code),
            None,
        );
        (subject, text, html)
    }
}

/// A notice reads better as short paragraphs than as one block.
pub(crate) fn mail_sentences(text: &str) -> Vec<String> {
    text.split_inclusive(". ").map(|part| part.trim().to_owned()).collect()
}

pub(crate) fn mail_password_changed(locale: &str) -> (String, String, String) {
    let loc = normalize_locale(Some(locale));
    if loc == "en" {
        let subject = "Oasis Aero - Your website password was changed".to_owned();
        let text = "Your Oasis Aero website password was changed. All website sessions were signed out. If this was not you, contact the server operator. Your Minecraft password was not changed.".to_owned();
        let html = wrap_account_html_for("en", "Website password changed", &mail_sentences(&text), None, None);
        (subject, text, html)
    } else {
        let subject = "Oasis Aero — Пароль от сайта изменён".to_owned();
        let text = "Пароль от вашего аккаунта на сайте Oasis Aero был изменён. Все активные сеансы на сайте завершены. Если это были не вы, срочно свяжитесь с администрацией сервера. Ваш игровой пароль в Minecraft не изменялся.".to_owned();
        let html = wrap_account_html_for("ru", "Пароль от сайта изменён", &mail_sentences(&text), None, None);
        (subject, text, html)
    }
}

pub(crate) fn mail_email_confirm(locale: &str, link: &str) -> (String, String, String) {
    let loc = normalize_locale(Some(locale));
    if loc == "en" {
        let subject = "Oasis Aero - Confirm your email address".to_owned();
        let text = format!(
            "Confirm this email address for your Oasis Aero website account:\n\n{link}\n\n\
             This link expires in 15 minutes and can be used once. Open the link and press Confirm email. If you did not request this, ignore this message."
        );
        let html = wrap_account_html_for(
            "en",
            "Confirm your email address",
            &[
                "Confirm this address for your Oasis Aero website account using the button or link below.".to_owned(),
                "This link expires in 15 minutes and can be used once. If you did not request this, you can safely ignore this message.".to_owned(),
            ],
            None,
            Some(("Confirm email address", link)),
        );
        (subject, text, html)
    } else {
        let subject = "Oasis Aero — Подтвердите адрес электронной почты".to_owned();
        let text = format!(
            "Подтвердите этот адрес электронной почты для вашего аккаунта на сайте Oasis Aero:\n\n{link}\n\n\
             Ссылка действует 15 минут и работает один раз. Откройте её и нажмите «Подтвердить почту». Если вы не запрашивали смену почты, проигнорируйте это письмо."
        );
        let html = wrap_account_html_for(
            "ru",
            "Подтвердите адрес электронной почты",
            &[
                "Подтвердите этот адрес для вашего аккаунта на сайте Oasis Aero по кнопке или ссылке ниже.".to_owned(),
                "Ссылка действует 15 минут и работает один раз. Если вы не запрашивали смену почты, просто проигнорируйте это письмо.".to_owned(),
            ],
            None,
            Some(("Подтвердить адрес почты", link)),
        );
        (subject, text, html)
    }
}

pub(crate) fn mail_email_change_notice(locale: &str) -> (String, String, String) {
    let loc = normalize_locale(Some(locale));
    if loc == "en" {
        let subject = "Oasis Aero - Email change requested".to_owned();
        let text = "Someone who entered your current Oasis Aero website password requested an email change. The address changes only after the new mailbox is confirmed. If this was not you, change your password now; that cancels the pending change. Your Minecraft account is unchanged.".to_owned();
        let html = wrap_account_html_for("en", "Email change requested", &mail_sentences(&text), None, None);
        (subject, text, html)
    } else {
        let subject = "Oasis Aero — Запрос на смену почты".to_owned();
        let text = "Кто-то ввёл ваш текущий пароль на сайте Oasis Aero и запросил смену электронной почты. Адрес изменится только после подтверждения нового ящика. Если это были не вы, немедленно смените пароль на сайте — это отменит запрос. Ваш аккаунт Minecraft не затронут.".to_owned();
        let html = wrap_account_html_for("ru", "Запрос на смену почты", &mail_sentences(&text), None, None);
        (subject, text, html)
    }
}

pub(crate) fn build_account_mail(
    from_raw: &str,
    to: &str,
    subject: &str,
    text_body: String,
    html_body: String,
) -> Result<lettre::Message, StatusCode> {
    use lettre::Message;
    use lettre::message::MultiPart;
    let unavailable = || StatusCode::SERVICE_UNAVAILABLE;
    let sender = parse_sender_mailbox(from_raw)?;
    Message::builder()
        .from(sender.clone())
        .reply_to(sender)
        .to(to.parse().map_err(|_| StatusCode::BAD_REQUEST)?)
        .subject(subject)
        .multipart(MultiPart::alternative_plain_html(text_body, html_body))
        .map_err(|_| unavailable())
}

pub(crate) async fn send_account_mail(to: &str, subject: &str, text_body: String, html_body: String) -> Result<(), StatusCode> {
    use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
    use lettre::transport::smtp::authentication::Credentials;
    let unavailable = || StatusCode::SERVICE_UNAVAILABLE;
    let host = std::env::var("SMTP_HOST").ok().filter(|value| !value.trim().is_empty()).ok_or_else(unavailable)?;
    let from = std::env::var("SMTP_FROM").map_err(|_| unavailable())?;
    let tls = std::env::var("SMTP_TLS").unwrap_or_else(|_| "starttls".to_owned());
    let builder = match tls.as_str() {
        "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).map_err(|_| unavailable())?,
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&host).map_err(|_| unavailable())?,
        // Unencrypted SMTP is confined to the local development catcher.
        "none" if host == "mailpit" || host == "127.0.0.1" || host == "localhost" =>
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host),
        _ => return Err(unavailable()),
    };
    let default_port = if tls == "none" { 1025 } else if tls == "tls" { 465 } else { 587 };
    let mut builder = builder.port(env_i64("SMTP_PORT", default_port) as u16)
        .timeout(Some(std::time::Duration::from_secs(10)));
    let username = std::env::var("SMTP_USERNAME")
        .map(|value| value.trim().to_owned())
        .ok()
        .filter(|value| !value.is_empty());
    if let Some(username) = username {
        let password = std::env::var("SMTP_PASSWORD").map_err(|_| unavailable())?;
        builder = builder.credentials(Credentials::new(username, password));
    }
    let message = build_account_mail(&from, to, subject, text_body, html_body)?;
    // Bounded as a whole: the transport's own timeout restarts with every SMTP step.
    match tokio::time::timeout(MAIL_SEND_TIMEOUT, builder.build().send(message)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) => {
            // The reply text can quote the recipient's address, so log only its code.
            eprintln!("[error] email not sent: SMTP status {:?}, timeout {}", error.status(), error.is_timeout());
            Err(unavailable())
        }
        Err(_) => {
            eprintln!("[error] email not sent: no answer in {} s", MAIL_SEND_TIMEOUT.as_secs());
            Err(unavailable())
        }
    }
}

/// Shorter than the proxy's 15 s write timeout, so the player sees our error.
pub(crate) const MAIL_SEND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(12);

/// Sends a one-time code that is already stored and committed, so a slow mail server
/// never holds a database connection. If it cannot be sent, `undo` deletes the row
/// whose hash is `key`, which also lifts the resend cooldown. Runs as its own task:
/// a visitor closing the page must not skip the clean-up.
pub(crate) async fn send_code_mail(
    pool: &sqlx::PgPool,
    mails: Vec<(String, (String, String, String))>,
    undo: &'static str,
    key: String,
) -> Result<(), StatusCode> {
    let pool = pool.clone();
    let sending = MAIL_IN_PROGRESS.try_read();
    tokio::spawn(async move {
        let _sending = sending;
        for (to, (subject, text, html)) in mails {
            if let Err(status) = send_account_mail(&to, &subject, text, html).await {
                let _ = audit(&pool, "mail_failed", None, Some(&subject), None).await;
                sqlx::query(undo).bind(&key).execute(&pool).await.map_err(|e| internal_error(e))?;
                return Err(status);
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| internal_error(e))?
}
