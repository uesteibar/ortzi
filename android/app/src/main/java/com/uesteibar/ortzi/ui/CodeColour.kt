package com.uesteibar.ortzi.ui

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import com.uesteibar.ortzi.theme.OrtziColors

/**
 * The colour of code in a fenced block: weight and grey, never a hue (docs/design.md, "Replies").
 * The same rule as the Mac's `codeColour.ts`: words that a language keeps for itself and the keys of
 * a configuration file are bold, strings and numbers grey, comments lighter grey. The text stays the
 * code, so a copy gives it plain.
 */
private val keywords = (
    "as async await break case catch class const continue def default defer del do elif else enum " +
        "except export extends false final finally fn for from func function go if impl import in " +
        "interface is let loop match mod module mut new nil none not null or package private protected " +
        "pub public raise return self static struct super switch then this throw trait true try type " +
        "typeof undefined unless use val var void when where while with yield and end fun object " +
        "select insert update delete create table values into set join on group order by limit " +
        "echo fi esac done local"
    ).split(' ').toSet()

private val hashLanguages = ("sh bash zsh shell console python py yaml yml toml ruby rb r perl make makefile " +
    "dockerfile ini conf nix elixir ex").split(' ').toSet()
private val dashLanguages = setOf("sql", "lua", "haskell", "hs", "elm", "ada")

private val keyStyle = SpanStyle(fontWeight = FontWeight.Bold)
private val stringStyle = SpanStyle(color = OrtziColors.Ink2)
private val commentStyle = SpanStyle(color = OrtziColors.Ink3)

private fun Char.isWord() = isLetterOrDigit() || this == '_'

internal fun codeColour(code: String, language: String = ""): AnnotatedString = buildAnnotatedString {
    val lang = language.lowercase()
    val known = lang in hashLanguages
    val hashes = known || lang.isEmpty()
    val dashes = lang in dashLanguages
    var at = 0
    var lineStart = true
    while (at < code.length) {
        val c = code[at]
        val before = if (at == 0) '\n' else code[at - 1]
        var length = 0
        var style: SpanStyle? = null
        fun toLineEnd() = code.indexOf('\n', at).let { if (it < 0) code.length - at else it - at }
        when {
            code.startsWith("/*", at) -> {
                val end = code.indexOf("*/", at + 2)
                length = if (end < 0) code.length - at else end + 2 - at
                style = commentStyle
            }
            code.startsWith("<!--", at) -> {
                val end = code.indexOf("-->", at + 4)
                length = if (end < 0) code.length - at else end + 3 - at
                style = commentStyle
            }
            code.startsWith("//", at) && !(before.isWord() || before == ':') ||
                c == '#' && hashes && (if (known) !(before.isWord() || before == '$') else before.isWhitespace()) ||
                code.startsWith("--", at) && dashes -> {
                length = toLineEnd()
                style = commentStyle
            }
            c == '"' || c == '\'' || c == '`' -> {
                val end = closingQuote(code, at, c)
                if (end > 0 && !(c == '\'' && before.isWord())) {
                    length = end + 1 - at
                    style = stringStyle
                }
            }
            c.isDigit() && !(before.isWord() || before == '.') -> {
                var end = at + 1
                while (end < code.length && (code[end].isLetterOrDigit() || code[end] == '_' || code[end] == '.')) end++
                length = end - at
                style = stringStyle
            }
            (c.isLetter() || c == '_') && !(before.isWord() || before == '$') -> {
                var end = at + 1
                while (end < code.length && (code[end].isWord() || code[end] == '-')) end++
                while (end > at + 1 && code[end - 1] == '-') end--
                length = end - at
                val word = code.substring(at, end)
                val rest = code.substring(end).trimStart(' ', '\t')
                val key = lineStart && rest.startsWith(':') && (rest.length == 1 || rest[1].isWhitespace())
                if (key || word in keywords) style = keyStyle
            }
        }
        if (length == 0) length = 1
        val piece = code.substring(at, at + length)
        if (style != null) withStyle(style) { append(piece) } else append(piece)
        if ('\n' in piece) lineStart = true else if (!piece.all { it.isWhitespace() || it == '-' }) lineStart = false
        at += length
    }
}

/** Where a string that begins at [start] with [quote] ends on its line. -1: it does not. */
private fun closingQuote(code: String, start: Int, quote: Char): Int {
    var at = start + 1
    while (at < code.length) {
        val c = code[at]
        when {
            c == '\\' -> at++
            c == quote -> return at
            c == '\n' && quote != '`' -> return -1
        }
        at++
    }
    return -1
}
