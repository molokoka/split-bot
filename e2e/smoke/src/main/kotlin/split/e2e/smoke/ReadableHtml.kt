package split.e2e.smoke

private val TABLE = Regex("""<table[^>]*>(.*?)</table>""", RegexOption.DOT_MATCHES_ALL)
private val CELL = Regex("""<t[hd][^>]*>(.*?)</t[hd]>""", RegexOption.DOT_MATCHES_ALL)

private val SHOWN_AS =
    listOf(
        "<h3>" to "# ",
        "</h3>" to "",
        "<p>" to "",
        "</p>" to "",
        "<b>" to "",
        "</b>" to "",
        "<i>" to "",
        "</i>" to "",
        "<tg-spoiler>" to "(hidden: ",
        "</tg-spoiler>" to ")",
        "<br>" to "\n",
    )

fun readableHtml(html: String): List<String> {
    val tables = TABLE.findAll(html).toList()
    val starts = listOf(0) + tables.map { it.range.last + 1 }
    val ends = tables.map { it.range.first } + html.length
    return starts.indices.flatMap { index ->
        textLines(html.substring(starts[index], ends[index])) +
            tables.getOrNull(index)?.let { tableLines(it.groupValues[1]) }.orEmpty()
    }
}

private fun tableLines(rows: String): List<String> {
    val cells =
        rows
            .split("</tr>")
            .map { row -> CELL.findAll(row).map { RichTableCell(plainText(it.groupValues[1])) }.toList() }
            .filter { it.isNotEmpty() }
    return renderTable(RichTable(cells))
}

private fun textLines(html: String): List<String> {
    val text = plainText(html).trim('\n')
    return if (text.isEmpty()) emptyList() else text.lines()
}

private fun plainText(html: String): String {
    val shown = SHOWN_AS.fold(html) { text, (tag, shown) -> text.replace(tag, shown) }
    require('<' !in shown) { "the readable view knows no such tag: $shown" }
    return shown.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
