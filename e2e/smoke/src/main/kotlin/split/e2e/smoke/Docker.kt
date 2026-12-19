package split.e2e.smoke

const val DOCKER_NOT_RUNNING = "Docker isn't running, start Docker Desktop or run `colima start`"

fun CommandRunner.requireDockerRunning() {
    check(run(listOf("docker", "info")).succeeded) { DOCKER_NOT_RUNNING }
}
