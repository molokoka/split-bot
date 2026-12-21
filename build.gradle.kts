// A Test task, so `test --tests ...` still works, that runs the smoke module's unit tests but not its Docker smoke suite.
tasks.register<Test>("test") {
    testClassesDirs = files()
    classpath = files()
    filter.isFailOnNoMatchingTests = false
    binaryResultsDirectory.set(layout.buildDirectory.dir("test-results/test/binary"))
    reports.html.outputLocation.set(layout.buildDirectory.dir("reports/tests/test"))
    reports.junitXml.outputLocation.set(layout.buildDirectory.dir("test-results/test"))
    findProject(":e2e:smoke")?.let { dependsOn("${it.path}:unitTest") }
}
