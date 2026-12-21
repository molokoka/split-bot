package io.kotest.provided

import io.kotest.core.config.AbstractProjectConfig
import io.kotest.core.extensions.Extension
import io.kotest.core.extensions.ProjectExtension
import io.kotest.core.project.ProjectContext
import split.e2e.smoke.SmokeRun

// Kotest finds project config at this name, so it also applies when a single spec runs from the IDE.
class ProjectConfig : AbstractProjectConfig() {
    override fun extensions(): List<Extension> =
        listOf(
            object : ProjectExtension {
                override suspend fun interceptProject(
                    context: ProjectContext,
                    callback: suspend (ProjectContext) -> Unit,
                ) {
                    SmokeRun.compose.around { callback(context) }
                }
            },
        )
}
