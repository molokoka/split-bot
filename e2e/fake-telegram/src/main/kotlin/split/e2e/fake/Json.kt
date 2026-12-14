package split.e2e.fake

import kotlinx.serialization.json.Json

internal val json =
    Json {
        classDiscriminator = "type"
        ignoreUnknownKeys = true
        explicitNulls = false
    }
