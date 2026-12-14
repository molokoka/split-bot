package split.e2e.smoke

import java.io.File
import kotlin.time.Duration

const val FORWARDED_PORT = 43210

class RecordingCommandRunner(
    startAlive: Boolean = true,
    private val output: (List<String>) -> List<String> = ::kubectlPortForwardOutput,
    private val respond: (List<String>) -> CommandResult = { ok() },
) : CommandRunner {
    val commands = mutableListOf<List<String>>()
    val stopped = mutableListOf<List<String>>()
    var processesAlive = startAlive

    override fun run(
        command: List<String>,
        workingDir: File?,
    ): CommandResult {
        commands += command
        return respond(command)
    }

    override fun start(command: List<String>): RunningProcess {
        commands += command
        val lines = ArrayDeque(output(command))
        return object : RunningProcess {
            private var stoppedHere = false
            override val isAlive: Boolean get() = processesAlive && !stoppedHere

            override fun nextOutputLine(timeout: Duration): String? = lines.removeFirstOrNull()

            override fun stop() {
                stoppedHere = true
                stopped += command
            }
        }
    }

    fun commandLines(): List<String> = commands.map { it.joinToString(" ") }
}

fun kubectlPortForwardOutput(command: List<String>): List<String> =
    if ("port-forward" in command) {
        listOf("Forwarding from 127.0.0.1:$FORWARDED_PORT -> 8081", "Forwarding from [::1]:$FORWARDED_PORT -> 8081")
    } else {
        emptyList()
    }

fun ok(stdout: String = ""): CommandResult = CommandResult(0, stdout, "")

fun failed(stderr: String = "error"): CommandResult = CommandResult(1, "", stderr)
