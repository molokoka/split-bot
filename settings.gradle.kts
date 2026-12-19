rootProject.name = "split"

include("e2e:fake-telegram")
include("e2e:smoke")

// The kind and Compose suites need Docker, so each runs only when asked for by its full path.
val dockerSuites =
    mapOf(
        ":e2e:smoke:test" to "the kind cluster suite",
        ":e2e:smoke:composeTest" to "the Compose suite",
    )
val requested = gradle.startParameter.taskNames
val couldSelectSuite = requested.any { it.substringAfterLast(':') in setOf("test", "check", "build") }
dockerSuites.forEach { (task, what) ->
    if (requested.none { it == task || it == task.removePrefix(":") }) {
        gradle.startParameter.setExcludedTaskNames(gradle.startParameter.excludedTaskNames + task)
        if (couldSelectSuite) println("Skipping $task ($what); run it by that full path.")
    }
}
