package split.e2e.fake

import io.ktor.server.application.Application
import io.ktor.server.cio.CIO
import io.ktor.server.engine.embeddedServer
import io.ktor.server.routing.routing
import split.e2e.fake.botapi.botApiRoutes
import split.e2e.fake.control.controlRoutes
import split.e2e.fake.core.FakeTelegram

fun Application.fakeTelegram(telegram: FakeTelegram) {
    routing {
        botApiRoutes(telegram)
        controlRoutes(telegram)
    }
}

private const val DEFAULT_PORT = 8081

fun main() {
    val port = System.getenv("PORT")?.toInt() ?: DEFAULT_PORT
    embeddedServer(CIO, port = port, host = "0.0.0.0") { fakeTelegram(FakeTelegram()) }.start(wait = true)
}
