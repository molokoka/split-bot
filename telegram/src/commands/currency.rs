use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;
use split_core::GroupRepository;

use crate::BotResult;
use crate::api::TelegramApi;
use crate::router::CommandContext;
use crate::text::kt_trim;

static CURRENCY_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[A-Z]{3}$").expect("valid regex"));

pub struct CurrencyCommand {
    group_repository: Rc<dyn GroupRepository>,
    telegram_api: Rc<dyn TelegramApi>,
}

impl CurrencyCommand {
    pub fn new(group_repository: Rc<dyn GroupRepository>, telegram_api: Rc<dyn TelegramApi>) -> Self {
        Self {
            group_repository,
            telegram_api,
        }
    }

    pub fn handle(&self, context: &CommandContext) -> BotResult<()> {
        let code = kt_trim(&context.args).to_uppercase();
        if !CURRENCY_CODE.is_match(&code) {
            self.telegram_api.send_message(
                context.chat_id,
                "Usage: /currency <code>currency</code>, e.g. /currency EUR",
                None,
            )?;
            return Ok(());
        }
        self.group_repository.update_currency(&context.group_id, &code)?;
        self.telegram_api.send_message(
            context.chat_id,
            &format!(
                "Currency updated:\n\nThis group's default currency is now {code} — new expenses use {code} unless you set a different currency inline, e.g. <code>/split 90 USD dinner @bob</code>."
            ),
            None,
        )?;
        Ok(())
    }
}
