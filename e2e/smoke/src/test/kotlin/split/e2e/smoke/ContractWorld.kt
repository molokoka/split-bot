package split.e2e.smoke

class ContractWorld(
    val environment: SmokeEnvironment,
    val control: FakeControl,
    val runner: RecordingCommandRunner,
    val logged: List<String>,
    val dbExec: String,
)
