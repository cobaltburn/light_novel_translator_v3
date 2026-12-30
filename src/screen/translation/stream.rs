//! Streams each part's translation into its section.

use crate::{
    client::{Reply, compact_history, is_response_report, reply_stream, seed_history},
    error::Result,
    page::Activity,
    screen::Translation,
    server::TranslationRun,
};
use futures::StreamExt as _;
use gpui_kit::{AsyncWindowContext, WeakEntity};
use rig::{Agent, message::Message};

/// Reasoning this many times the size of the Japanese is a model that is stuck.
/// The same for every Think level, as some models reason at length whatever they
/// are told. Generous, as models often draft the translation while reasoning.
const REASONING_RATIO: usize = 10;
/// Extra bytes allowed on top, so that short sections aren't cut off.
const REASONING_ALLOWANCE: usize = 20_000;

/// Streams the translation of each part of `run` into `page`, in order.
pub(super) async fn translate_parts(
    this: &WeakEntity<Translation>,
    page: usize,
    run: TranslationRun,
    cx: &mut AsyncWindowContext,
) -> Result<()> {
    let TranslationRun {
        agent,
        history,
        seed,
        parts,
    } = run;
    // A history that fails to update is reported, and the run carries on.
    if let Some(history) = &history
        && let Err(error) = seed_history(history, seed).await
    {
        error.display_error("Failed to seed history", cx);
    }

    for (part, japanese) in parts {
        this.update(cx, |this, cx| {
            this.set_activity(page, Activity::Active(part + 1), cx)
        })?;
        if let Some(history) = &history
            && let Err(error) = compact_history(history).await
        {
            error.display_error("Failed to compact history", cx);
        }
        let result = translate_part(this, &agent, &japanese, page, part, cx).await;
        this.update(cx, |this, cx| this.clean_section(page, part, cx))?;
        result?;
        this.update_in(cx, |this, window, cx| this.backup(window, cx))?;
    }
    Ok(())
}

/// Streams a part's translation into its section. A bad chunk is reported and
/// read past; any other error ends the run. A runaway translation, or reasoning
/// that never gets to one, is cut off by dropping its stream, which leaves it out
/// of the history. Any text that arrived is kept for the page's checks to flag.
async fn translate_part(
    this: &WeakEntity<Translation>,
    agent: &Agent,
    japanese: &str,
    page: usize,
    part: usize,
    cx: &mut AsyncWindowContext,
) -> Result<()> {
    let reasoning_limit = reasoning_limit(japanese);
    let mut reasoning = 0;
    let mut replies = reply_stream(agent, Message::user(japanese));
    while let Some(reply) = replies.next().await {
        match reply {
            Ok(Reply::Text(text)) => {
                let runaway = this.update(cx, |this, cx| {
                    this.append_content(page, part, &text, cx);
                    this.is_runaway(page, part)
                })?;
                if runaway {
                    log::warn!("Page {page} part {} ran away and was stopped", part + 1);
                    break;
                }
            }
            Ok(Reply::Reasoning(text)) => {
                reasoning += text.len();
                if reasoning > reasoning_limit {
                    log::warn!(
                        "Page {page} part {} was stuck reasoning and was stopped",
                        part + 1
                    );
                    this.update(cx, |this, cx| {
                        this.reasoning_error(page, part, cx);
                    })?;
                    break;
                }
            }
            Ok(Reply::Truncated) => log::warn!("Page {page} part {} was cut off", part + 1),
            Err(error) if is_response_report(&error) => {
                error.display_error("Translation error", cx)
            }
            Err(error) => return Err(error),
        }
    }
    if reasoning > 0 {
        log::debug!(
            "Page {page} part {} reasoned for {reasoning} of {reasoning_limit} bytes",
            part + 1
        );
    }
    Ok(())
}

/// How many bytes of reasoning a model may spend on `japanese`.
fn reasoning_limit(japanese: &str) -> usize {
    japanese.len() * REASONING_RATIO + REASONING_ALLOWANCE
}

#[cfg(test)]
mod tests {
    use super::reasoning_limit;

    #[test]
    fn a_short_section_has_room_for_long_reasoning() {
        // About 3,000 tokens.
        assert!(reasoning_limit("第一章") > 12_000);
    }

    #[test]
    fn the_reasoning_limit_grows_with_the_text() {
        assert!(reasoning_limit(&"あ".repeat(2700)) > reasoning_limit("第一章"));
    }
}
