package split.e2e.fake

import io.kotest.core.spec.style.StringSpec
import io.kotest.matchers.collections.shouldBeEmpty
import io.kotest.matchers.collections.shouldHaveSize
import io.kotest.matchers.shouldBe
import io.kotest.property.Arb
import io.kotest.property.arbitrary.boolean
import io.kotest.property.arbitrary.element
import io.kotest.property.arbitrary.list
import io.kotest.property.checkAll
import io.ktor.client.request.get
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import split.e2e.fake.control.PostCallbackQuery
import split.e2e.fake.control.PostMessage
import split.e2e.fake.control.PostMyChatMember
import split.e2e.fake.control.PostUpdate
import split.e2e.fake.core.BotAlerted
import split.e2e.fake.core.BotDeleted
import split.e2e.fake.core.BotEdited
import split.e2e.fake.core.BotMembershipChanged
import split.e2e.fake.core.BotSent
import split.e2e.fake.core.Button
import split.e2e.fake.core.ChatEvent
import split.e2e.fake.core.FakeTelegram
import split.e2e.fake.core.PostedUpdate
import split.e2e.fake.core.TgChat
import split.e2e.fake.core.TgUser
import split.e2e.fake.core.UnhandledCall
import split.e2e.fake.core.UserSent
import split.e2e.fake.core.UserTapped
import kotlin.time.Duration.Companion.milliseconds

private val json = Json { classDiscriminator = "type" }

private const val GROUP = -100L
private val group = TgChat(GROUP, "group")
private val alice = TgUser(1, "Alice", "alice")
private val bobby = TgUser(2, "Bob", "bobby")

private fun fakeTest(block: suspend ApplicationTestBuilder.(FakeTelegram) -> Unit) =
    testApplication {
        val telegram = FakeTelegram(awaitTimeout = 300.milliseconds)
        application { fakeTelegram(telegram) }
        block(telegram)
    }

private suspend fun ApplicationTestBuilder.postUpdate(update: PostUpdate): PostedUpdate {
    val response =
        client.post("/control/updates") {
            contentType(ContentType.Application.Json)
            setBody(json.encodeToString(PostUpdate.serializer(), update))
        }
    response.status shouldBe HttpStatusCode.OK
    return json.decodeFromString(PostedUpdate.serializer(), response.bodyAsText())
}

private suspend fun ApplicationTestBuilder.say(
    from: TgUser,
    text: String,
    replyTo: Long? = null,
) = postUpdate(PostMessage(group, from, text, replyTo))

private suspend fun ApplicationTestBuilder.botCall(
    method: String,
    body: String,
): HttpResponse =
    client.post("/botTOKEN/$method") {
        contentType(ContentType.Application.Json)
        setBody(body)
    }

private suspend fun ApplicationTestBuilder.botSends(
    text: String,
    replyMarkup: String? = null,
): Long {
    val markup = replyMarkup?.let { ""","reply_markup":$it""" } ?: ""
    val response = botCall("sendMessage", """{"chat_id":$GROUP,"text":"$text","parse_mode":"HTML"$markup}""")
    response.status shouldBe HttpStatusCode.OK
    return Json
        .parseToJsonElement(response.bodyAsText())
        .jsonObject["result"]!!
        .jsonObject["message_id"]!!
        .jsonPrimitive.long
}

private suspend fun ApplicationTestBuilder.getUpdates(query: String): List<JsonObject> {
    val response = client.get("/botTOKEN/getUpdates?$query")
    response.status shouldBe HttpStatusCode.OK
    return Json
        .parseToJsonElement(response.bodyAsText())
        .jsonObject["result"]!!
        .jsonArray
        .map { it.jsonObject }
}

private suspend fun ApplicationTestBuilder.timeline(chatId: Long = GROUP): List<ChatEvent> =
    json.decodeFromString(
        kotlinx.serialization.builtins.ListSerializer(ChatEvent.serializer()),
        client.get("/control/chats/$chatId").bodyAsText(),
    )

private suspend fun ApplicationTestBuilder.unhandled(): List<UnhandledCall> =
    json.decodeFromString(
        kotlinx.serialization.builtins.ListSerializer(UnhandledCall.serializer()),
        client.get("/control/unhandled").bodyAsText(),
    )

private suspend fun ApplicationTestBuilder.botPolling(): Boolean =
    Json
        .parseToJsonElement(client.get("/control/health").bodyAsText())
        .jsonObject["botPolling"]!!
        .jsonPrimitive.boolean

class FakeTelegramServerSpec :
    StringSpec({
        "await on a confirmed update answers 200" {
            fakeTest {
                val posted = say(alice, "/balance")
                getUpdates("offset=${posted.updateId + 1}&timeout=0")

                client.get("/control/await?updateId=${posted.updateId}").status shouldBe HttpStatusCode.OK
            }
        }

        "await on an update the bot has not confirmed answers 408 after the await timeout" {
            fakeTest {
                val posted = say(alice, "/balance")
                getUpdates("timeout=0")

                client.get("/control/await?updateId=${posted.updateId}").status shouldBe HttpStatusCode.RequestTimeout
            }
        }

        "await on a never-enqueued update answers 404" {
            fakeTest {
                client.get("/control/await?updateId=42").status shouldBe HttpStatusCode.NotFound
            }
        }

        "an unknown bot method answers 404 and is recorded as unhandled" {
            fakeTest {
                val response = botCall("sendPhoto", """{"chat_id":$GROUP}""")

                response.status shouldBe HttpStatusCode.NotFound
                Json
                    .parseToJsonElement(response.bodyAsText())
                    .jsonObject["ok"]!!
                    .jsonPrimitive.boolean shouldBe false
                unhandled().map { it.method } shouldBe listOf("sendPhoto")
            }
        }

        "editing an unknown message answers 400 and is recorded as unhandled" {
            fakeTest {
                val response =
                    botCall("editMessageText", """{"chat_id":$GROUP,"message_id":9,"text":"x","parse_mode":"HTML"}""")

                response.status shouldBe HttpStatusCode.BadRequest
                Json
                    .parseToJsonElement(response.bodyAsText())
                    .jsonObject["ok"]!!
                    .jsonPrimitive.boolean shouldBe false
                unhandled().map { it.method } shouldBe listOf("editMessageText")
            }
        }

        "deleting an unknown message answers 400 and is recorded as unhandled" {
            fakeTest {
                val response = botCall("deleteMessage", """{"chat_id":$GROUP,"message_id":9}""")

                response.status shouldBe HttpStatusCode.BadRequest
                unhandled().map { it.method } shouldBe listOf("deleteMessage")
            }
        }

        "health shows the bot polling only once it has called getUpdates" {
            fakeTest {
                botPolling() shouldBe false
                getUpdates("timeout=0")
                botPolling() shouldBe true
            }
        }

        "after a health reset the bot counts as polling only once it polls again" {
            fakeTest {
                getUpdates("timeout=0")
                client.post("/control/health/reset").status shouldBe HttpStatusCode.OK
                botPolling() shouldBe false
                getUpdates("timeout=0")
                botPolling() shouldBe true
            }
        }

        "user and bot messages share the chat's message id counter, starting at 1" {
            fakeTest {
                say(alice, "/split 90 dinner @bobby").messageId shouldBe 1
                botSends("Split how?") shouldBe 2
                say(bobby, "hi").messageId shouldBe 3
                postUpdate(PostMessage(TgChat(2, "private"), bobby, "/start")).messageId shouldBe 1
            }
        }

        "message ids strictly increase per chat" {
            checkAll(Arb.list(Arb.boolean(), 1..20)) { userTurns ->
                fakeTest {
                    val ids =
                        userTurns.map { userTurn ->
                            if (userTurn) say(alice, "hello").messageId!! else botSends("hi")
                        }
                    ids shouldBe (1L..userTurns.size).toList()
                }
            }
        }

        "a queued message reaches getUpdates as a Telegram update" {
            fakeTest {
                val first = say(alice, "/split 90 dinner")
                val replied = say(bobby, "40", replyTo = first.messageId)

                val updates = getUpdates("timeout=0")

                updates shouldHaveSize 2
                val message = updates[1]["message"]!!.jsonObject
                updates[1]["update_id"]!!.jsonPrimitive.long shouldBe replied.updateId
                message["message_id"]!!.jsonPrimitive.long shouldBe replied.messageId
                message["text"]!!.jsonPrimitive.content shouldBe "40"
                message["chat"]!!.jsonObject["id"]!!.jsonPrimitive.long shouldBe GROUP
                message["from"]!!.jsonObject["username"]!!.jsonPrimitive.content shouldBe "bobby"
                message["reply_to_message"]!!.jsonObject["message_id"]!!.jsonPrimitive.long shouldBe first.messageId
            }
        }

        "a tap becomes a callback query on that message and is labelled from its keyboard" {
            fakeTest {
                say(alice, "/split 90 dinner @bobby")
                val keyboard = """{"inline_keyboard":[[{"text":"Equal","callback_data":"eq"}]]}"""
                val messageId = botSends("Split how?", keyboard)

                postUpdate(PostCallbackQuery(group, alice, messageId, "eq"))

                val callback = getUpdates("timeout=0").last()["callback_query"]!!.jsonObject
                callback["data"]!!.jsonPrimitive.content shouldBe "eq"
                callback["message"]!!.jsonObject["message_id"]!!.jsonPrimitive.long shouldBe messageId
                callback["from"]!!.jsonObject["id"]!!.jsonPrimitive.long shouldBe 1
                timeline().last() shouldBe UserTapped("alice", messageId, "Equal", "eq")
            }
        }

        "the timeline records sends, force replies, edits, deletes, stale taps and alerts in order" {
            fakeTest {
                say(alice, "/split 90 dinner @bobby")
                val keyboard = """{"inline_keyboard":[[{"text":"Equal","callback_data":"eq"}]]}"""
                val choice = botSends("Split how?", keyboard)
                botCall(
                    "sendMessage",
                    """{"chat_id":$GROUP,"text":"How much?","parse_mode":"HTML","reply_markup":{"force_reply":true}}""",
                ).status shouldBe HttpStatusCode.OK
                botCall(
                    "editMessageText",
                    """{"chat_id":$GROUP,"message_id":$choice,"text":"Done","parse_mode":"HTML"}""",
                ).status shouldBe HttpStatusCode.OK
                botCall("deleteMessage", """{"chat_id":$GROUP,"message_id":3}""").status shouldBe HttpStatusCode.OK
                val tap = postUpdate(PostCallbackQuery(group, alice, choice, "eq"))
                val callbackId =
                    getUpdates("timeout=0")
                        .single { it["update_id"]!!.jsonPrimitive.long == tap.updateId }["callback_query"]!!
                        .jsonObject["id"]!!
                        .jsonPrimitive.content
                val answer = """{"callback_query_id":"$callbackId","text":"Nope","show_alert":true}"""
                botCall("answerCallbackQuery", answer).status shouldBe HttpStatusCode.OK

                timeline() shouldBe
                    listOf(
                        UserSent("alice", 1, "/split 90 dinner @bobby"),
                        BotSent(2, text = "Split how?", keyboard = listOf(listOf(Button("Equal", "eq")))),
                        BotSent(3, text = "How much?", isForceReply = true),
                        BotEdited(2, text = "Done"),
                        BotDeleted(3),
                        UserTapped("alice", 2, "eq", "eq"),
                        BotAlerted("alice", "Nope", showAlert = true),
                    )
                unhandled().shouldBeEmpty()
            }
        }

        "rich messages are stored as sent" {
            fakeTest {
                val rich = """{"blocks":[{"type":"paragraph","text":"Hi"}]}"""
                val response = botCall("sendRichMessage", """{"chat_id":$GROUP,"rich_message":$rich}""")

                response.status shouldBe HttpStatusCode.OK

                timeline() shouldBe listOf(BotSent(1, richMessage = Json.parseToJsonElement(rich)))
            }
        }

        "html rich messages are stored as sent and as edited, with their keyboards" {
            fakeTest {
                val sent = """{"html":"<details><summary>lock file</summary>a &amp; b</details>"}"""
                val edited = """{"html":"<p>lock file: <b>kept</b></p>"}"""
                val markup = """{"inline_keyboard":[[{"text":"Keep","callback_data":"keep"}]]}"""
                botCall("sendRichMessage", """{"chat_id":$GROUP,"rich_message":$sent,"reply_markup":$markup}""")
                    .status shouldBe HttpStatusCode.OK
                botCall("editMessageText", """{"chat_id":$GROUP,"message_id":1,"rich_message":$edited}""")
                    .status shouldBe HttpStatusCode.OK

                timeline() shouldBe
                    listOf(
                        BotSent(
                            1,
                            richMessage = Json.parseToJsonElement(sent),
                            keyboard = listOf(listOf(Button("Keep", "keep"))),
                        ),
                        BotEdited(1, richMessage = Json.parseToJsonElement(edited)),
                    )
                unhandled().shouldBeEmpty()
            }
        }

        "a rich message needs exactly one of html, markdown and blocks" {
            fakeTest {
                botSends("Split how?")
                val both = """{"html":"<p>Hi</p>","blocks":[{"type":"paragraph","text":"Hi"}]}"""
                listOf("{}", both).forEach { rich ->
                    botCall("sendRichMessage", """{"chat_id":$GROUP,"rich_message":$rich}""")
                        .status shouldBe HttpStatusCode.BadRequest
                    botCall("editMessageText", """{"chat_id":$GROUP,"message_id":1,"rich_message":$rich}""")
                        .status shouldBe HttpStatusCode.BadRequest
                }

                timeline() shouldHaveSize 1
                unhandled().map { it.method } shouldBe
                    listOf("sendRichMessage", "editMessageText", "sendRichMessage", "editMessageText")
            }
        }

        "the chat's first user is its administrator" {
            fakeTest {
                say(alice, "hi")
                say(bobby, "hi")

                val admins =
                    Json
                        .parseToJsonElement(client.get("/botTOKEN/getChatAdministrators?chat_id=$GROUP").bodyAsText())
                        .jsonObject["result"]!!
                        .jsonArray
                admins.map {
                    it.jsonObject["user"]!!
                        .jsonObject["id"]!!
                        .jsonPrimitive.long
                } shouldBe listOf(1L)
            }
        }

        "reset clears chats but keeps update ids" {
            fakeTest {
                say(alice, "/split 90 dinner @bobby")
                botSends("Split how?")
                botCall("sendPhoto", """{"chat_id":$GROUP}""")
                val before = postUpdate(PostMessage(TgChat(1, "private"), alice, "/start"))
                getUpdates("offset=${before.updateId + 1}&timeout=0")

                client.post("/control/reset").status shouldBe HttpStatusCode.OK

                timeline().shouldBeEmpty()
                timeline(1).shouldBeEmpty()
                unhandled().shouldBeEmpty()
                val after = say(bobby, "hi")
                after.messageId shouldBe 1
                after.updateId shouldBe before.updateId + 1
                getUpdates("timeout=0").map { it["update_id"]!!.jsonPrimitive.long } shouldBe listOf(after.updateId)
            }
        }

        "reset with an unconfirmed update answers 409" {
            fakeTest {
                say(alice, "/split 90 dinner @bobby")
                getUpdates("timeout=0")

                client.post("/control/reset").status shouldBe HttpStatusCode.Conflict

                timeline() shouldHaveSize 1
            }
        }

        "a posted membership change reaches getUpdates as my_chat_member" {
            fakeTest {
                val posted = postUpdate(PostMyChatMember(group, alice, oldStatus = "left", newStatus = "member"))

                posted.messageId shouldBe null
                val update = getUpdates("timeout=0").single()
                update["update_id"]!!.jsonPrimitive.long shouldBe posted.updateId
                val change = update["my_chat_member"]!!.jsonObject
                change["chat"]!!.jsonObject["id"]!!.jsonPrimitive.long shouldBe GROUP
                change["from"]!!.jsonObject["username"]!!.jsonPrimitive.content shouldBe "alice"
                change["old_chat_member"]!!.jsonObject["status"]!!.jsonPrimitive.content shouldBe "left"
                change["new_chat_member"]!!.jsonObject["status"]!!.jsonPrimitive.content shouldBe "member"
                timeline() shouldBe listOf(BotMembershipChanged("alice", "left", "member"))
            }
        }

        "the fake passes any membership status pair through" {
            val statuses = Arb.element("creator", "administrator", "member", "restricted", "left", "kicked", "odd")
            checkAll(statuses, statuses) { old, new ->
                fakeTest {
                    postUpdate(PostMyChatMember(group, bobby, oldStatus = old, newStatus = new))

                    val change = getUpdates("timeout=0").single()["my_chat_member"]!!.jsonObject
                    change["old_chat_member"]!!.jsonObject["status"]!!.jsonPrimitive.content shouldBe old
                    change["new_chat_member"]!!.jsonObject["status"]!!.jsonPrimitive.content shouldBe new
                    timeline() shouldBe listOf(BotMembershipChanged("bobby", old, new))
                }
            }
        }

        "setMyCommands is accepted" {
            fakeTest {
                botCall("setMyCommands", """{"commands":[{"command":"split","description":"Split"}]}""")
                    .status shouldBe HttpStatusCode.OK
                unhandled().shouldBeEmpty()
            }
        }
    })
