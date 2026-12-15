package split.e2e.fake.botapi

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe
import kotlinx.serialization.json.Json
import split.e2e.fake.core.BOT_USER
import split.e2e.fake.core.CallbackUpdate
import split.e2e.fake.core.MessageSnapshot
import split.e2e.fake.core.MessageUpdate
import split.e2e.fake.core.MyChatMemberUpdate
import split.e2e.fake.core.TgChat
import split.e2e.fake.core.TgUser

private val chat = TgChat(-100, "group")
private val alice = TgUser(1, "Alice", "alice")
private val question = MessageSnapshot(chat, 1, alice, "/split", null, null)
private val answer = MessageSnapshot(chat, 2, BOT_USER, "Split how?", null, null)

class TelegramWireSpec :
    StringSpec({
        "a message update carries the message and the message it replies to" {
            TelegramWire.updateJson(MessageUpdate(7, 1_700, answer, replyTo = question)) shouldBe
                Json.parseToJsonElement(
                    """
                    {"update_id":7,"message":{"message_id":2,
                      "from":{"id":999999,"first_name":"SplitE2EBot","username":"SplitE2EBot","is_bot":true},
                      "chat":{"id":-100,"type":"group"},"date":1700,"text":"Split how?",
                      "reply_to_message":{"message_id":1,"from":{"id":1,"first_name":"Alice","username":"alice"},
                        "chat":{"id":-100,"type":"group"},"date":1700,"text":"/split"}}}
                    """,
                )
        }

        "a callback update carries its id, sender, message and data" {
            TelegramWire.updateJson(CallbackUpdate(8, 1_700, "cbq-8", alice, answer, "eq")) shouldBe
                Json.parseToJsonElement(
                    """
                    {"update_id":8,"callback_query":{"id":"cbq-8",
                      "from":{"id":1,"first_name":"Alice","username":"alice"},
                      "message":{"message_id":2,
                        "from":{"id":999999,"first_name":"SplitE2EBot","username":"SplitE2EBot","is_bot":true},
                        "chat":{"id":-100,"type":"group"},"date":1700,"text":"Split how?"},
                      "data":"eq"}}
                    """,
                )
        }

        "my_chat_member json carries both statuses and the bot user" {
            TelegramWire.updateJson(MyChatMemberUpdate(9, 1_700, chat, alice, "left", "member")) shouldBe
                Json.parseToJsonElement(
                    """
                    {"update_id":9,"my_chat_member":{
                      "chat":{"id":-100,"type":"group"},
                      "from":{"id":1,"first_name":"Alice","username":"alice"},
                      "date":1700,
                      "old_chat_member":{"status":"left",
                        "user":{"id":999999,"first_name":"SplitE2EBot","username":"SplitE2EBot","is_bot":true}},
                      "new_chat_member":{"status":"member",
                        "user":{"id":999999,"first_name":"SplitE2EBot","username":"SplitE2EBot","is_bot":true}}}}
                    """,
                )
        }

        "an administrator is the user as chat creator" {
            TelegramWire.administratorJson(alice) shouldBe
                Json.parseToJsonElement(
                    """{"status":"creator","user":{"id":1,"first_name":"Alice","username":"alice"}}""",
                )
        }

        "results and errors are wrapped in Telegram's envelope" {
            Json.parseToJsonElement(TelegramWire.ok(Json.parseToJsonElement("true"))) shouldBe
                Json.parseToJsonElement("""{"ok":true,"result":true}""")
            Json.parseToJsonElement(TelegramWire.error(404, "Not Found: method not found")) shouldBe
                Json.parseToJsonElement("""{"ok":false,"error_code":404,"description":"Not Found: method not found"}""")
        }
    })
