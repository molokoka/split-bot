package split.e2e.fake.core

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.shouldBe

class ChatLogSpec :
    StringSpec({
        "a message snapshot does not change when the bot later edits the message" {
            val log = ChatLog()
            val keyboard = listOf(listOf(Button("Equal", "eq")))
            val sent = log.botSent(-100, "Split how?", null, keyboard, isForceReply = false)

            val edited = log.botEdited(-100, sent.messageId, "Done", null, null)

            sent.text shouldBe "Split how?"
            sent.keyboard shouldBe keyboard
            edited?.text shouldBe "Done"
            log.message(-100, sent.messageId) shouldBe edited
        }
    })
