package split.telegram

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

class TelegramApiBaseUrlSpec :
    StringSpec({
        "base url defaults to api.telegram.org when unset" {
            telegramApiBaseUrl { null } shouldBe "https://api.telegram.org"
        }

        "the base url comes from TELEGRAM_API_BASE_URL when set" {
            val env = mapOf("TELEGRAM_API_BASE_URL" to "http://fake-telegram:8081")
            telegramApiBaseUrl { env[it] } shouldBe "http://fake-telegram:8081"
        }

        "a blank TELEGRAM_API_BASE_URL falls back to api.telegram.org" {
            telegramApiBaseUrl { " " } shouldBe "https://api.telegram.org"
        }

        "a trailing slash on TELEGRAM_API_BASE_URL is dropped" {
            telegramApiBaseUrl { "http://fake-telegram:8081/" } shouldBe "http://fake-telegram:8081"
        }
    })
