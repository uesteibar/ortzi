package com.uesteibar.ortzi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.BaselineShift
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em

/**
 * Formulas on the phone: a part of TeX, drawn by the app itself. What it draws: letters, digits and
 * signs, Greek, the usual symbols and arrows, `^` and `_`, `\frac`, `\sqrt`, `\text`, `\mathbb`,
 * `\left`/`\right` and accents. A formula in a line shows a fraction as `a/b`; one on lines of its
 * own stacks it. What it cannot draw (matrices, `\begin` and the like, alignments, a command that it
 * does not know) does not parse, and the formula stays as the bot wrote it.
 */
internal sealed interface Tex {
    data class Row(val items: List<Tex>) : Tex
    data class Sym(val text: String, val italic: Boolean = false) : Tex
    data class Scripts(val base: Tex, val sup: Tex?, val sub: Tex?) : Tex
    data class Frac(val num: Tex, val den: Tex) : Tex
    data class Root(val body: Tex, val index: Tex?) : Tex
    /** [mark] is a combining mark that goes over each letter. */
    data class Over(val body: Tex, val mark: Char) : Tex
}

private val symbols: Map<String, String> = buildMap {
    val greek = "alpha α beta β gamma γ delta δ epsilon ϵ varepsilon ε zeta ζ eta η theta θ vartheta ϑ " +
        "iota ι kappa κ lambda λ mu μ nu ν xi ξ pi π varpi ϖ rho ρ varrho ϱ sigma σ varsigma ς tau τ " +
        "upsilon υ phi ϕ varphi φ chi χ psi ψ omega ω Gamma Γ Delta Δ Theta Θ Lambda Λ Xi Ξ Pi Π " +
        "Sigma Σ Upsilon Υ Phi Φ Psi Ψ Omega Ω"
    val signs = "infty ∞ pm ± mp ∓ times × div ÷ cdot ⋅ ast ∗ star ⋆ circ ∘ bullet ∙ leq ≤ le ≤ geq ≥ " +
        "ge ≥ neq ≠ ne ≠ approx ≈ equiv ≡ sim ∼ simeq ≃ cong ≅ propto ∝ ll ≪ gg ≫ to → rightarrow → " +
        "leftarrow ← Rightarrow ⇒ Leftarrow ⇐ leftrightarrow ↔ Leftrightarrow ⇔ mapsto ↦ implies ⟹ " +
        "iff ⟺ uparrow ↑ downarrow ↓ in ∈ notin ∉ ni ∋ subset ⊂ subseteq ⊆ supset ⊃ supseteq ⊇ cup ∪ " +
        "cap ∩ setminus ∖ emptyset ∅ varnothing ∅ forall ∀ exists ∃ neg ¬ land ∧ lor ∨ wedge ∧ vee ∨ " +
        "partial ∂ nabla ∇ sum ∑ prod ∏ int ∫ iint ∬ oint ∮ ldots … cdots ⋯ dots … vdots ⋮ prime ′ " +
        "angle ∠ perp ⊥ parallel ∥ mid ∣ langle ⟨ rangle ⟩ lceil ⌈ rceil ⌉ lfloor ⌊ rfloor ⌋ hbar ℏ " +
        "ell ℓ Re ℜ Im ℑ aleph ℵ degree ° top ⊤ bot ⊥ oplus ⊕ otimes ⊗ | ‖ lvert | rvert | vert | " +
        "lbrace { rbrace } backslash \\"
    for (list in listOf(greek, signs)) {
        list.split(' ').chunked(2).forEach { (name, sign) -> put(name, sign) }
    }
    listOf("quad" to "\u2003", "qquad" to "\u2003\u2003", "," to "\u2009", ";" to "\u2005", ":" to "\u2005",
        "!" to "", " " to " ", "{" to "{", "}" to "}", "%" to "%", "$" to "$", "_" to "_", "&" to "&",
        "#" to "#").forEach { put(it.first, it.second) }
}

private val functions = setOf(
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "log", "ln", "lg", "exp", "lim", "max", "min", "sup", "inf", "det", "gcd", "deg", "dim", "ker", "arg", "Pr",
)
private val accents = mapOf(
    "overline" to '\u0305', "bar" to '\u0304', "hat" to '\u0302', "widehat" to '\u0302', "vec" to '\u20D7',
    "dot" to '\u0307', "ddot" to '\u0308', "tilde" to '\u0303', "widetilde" to '\u0303',
)
private val blackboard = mapOf('R' to "ℝ", 'N' to "ℕ", 'Z' to "ℤ", 'Q' to "ℚ", 'C' to "ℂ", 'P' to "ℙ")
private val ignored = setOf("displaystyle", "textstyle", "limits", "nolimits", "big", "Big", "bigg", "Bigg",
    "bigl", "bigr", "Bigl", "Bigr", "left", "right", "middle")
private val plainText = setOf("text", "textrm", "mathrm", "operatorname", "mathit", "mathbf", "textbf",
    "textit", "mathsf", "mathtt", "boldsymbol")
private val fractions = setOf("frac", "dfrac", "tfrac", "cfrac")

/** The tree of a formula, or null when it does not parse here. */
internal fun parseTex(tex: String): Tex? = try {
    TexReader(tex).run {
        val row = row()
        if (at < text.length) null else row
    }
} catch (_: NotTex) {
    null
}

private class NotTex : Exception()

private class TexReader(val text: String) {
    var at = 0

    fun row(): Tex.Row {
        val items = ArrayList<Tex>()
        while (true) {
            skipSpaces()
            if (at >= text.length || text[at] == '}' || text[at] == ']' && closesIndex) break
            items.add(scripted(primary() ?: continue))
        }
        return Tex.Row(items)
    }

    var closesIndex = false

    private fun skipSpaces() {
        while (at < text.length && text[at].isWhitespace()) at++
    }

    private fun scripted(base: Tex): Tex {
        var sup: Tex? = null
        var sub: Tex? = null
        while (true) {
            skipSpaces()
            val c = text.getOrNull(at)
            if (c == '\'') {
                at++
                sup = join(sup, Tex.Sym("′"))
                continue
            }
            if (c != '^' && c != '_') break
            at++
            val script = argument()
            if (c == '^') {
                if (sup != null && sup !is Tex.Row) throw NotTex()
                sup = join(sup, script)
            } else {
                if (sub != null) throw NotTex()
                sub = script
            }
        }
        return if (sup == null && sub == null) base else Tex.Scripts(base, sup, sub)
    }

    private fun join(a: Tex?, b: Tex): Tex = if (a == null) b else Tex.Row(listOf(a, b))

    /** A group, or one sign. */
    private fun argument(): Tex {
        skipSpaces()
        if (at >= text.length) throw NotTex()
        return if (text[at] == '{') group() else primary() ?: throw NotTex()
    }

    private fun group(): Tex {
        if (text.getOrNull(at) != '{') throw NotTex()
        at++
        val row = row()
        if (text.getOrNull(at) != '}') throw NotTex()
        at++
        return row
    }

    /** The words of a group as they are, for `\text`. */
    private fun rawGroup(): String {
        skipSpaces()
        if (text.getOrNull(at) != '{') throw NotTex()
        var depth = 0
        val start = at + 1
        while (at < text.length) {
            when (text[at]) {
                '{' -> depth++
                '}' -> if (--depth == 0) {
                    at++
                    return text.substring(start, at - 1)
                }
            }
            at++
        }
        throw NotTex()
    }

    /** One thing, or null for what shows nothing. */
    private fun primary(): Tex? {
        val c = text[at]
        return when {
            c == '{' -> group()
            c == '\\' -> command()
            c == '&' || c == '^' || c == '_' || c == '}' -> throw NotTex()
            c.isLetter() -> {
                at++
                Tex.Sym(c.toString(), italic = true)
            }
            c.isDigit() -> {
                val start = at
                while (at < text.length && (text[at].isDigit() || text[at] == '.' &&
                        text.getOrNull(at + 1)?.isDigit() == true)) at++
                Tex.Sym(text.substring(start, at))
            }
            else -> {
                at++
                Tex.Sym(
                    when (c) {
                        '-' -> " − "
                        '*' -> "∗"
                        '<', '>', '=', '+' -> " $c "
                        else -> c.toString()
                    },
                )
            }
        }
    }

    private fun command(): Tex? {
        at++
        if (at >= text.length) throw NotTex()
        val start = at
        if (text[at].isLetter()) {
            while (at < text.length && text[at].isLetter()) at++
        } else {
            at++
        }
        val name = text.substring(start, at)
        return when {
            name == "\\" -> throw NotTex()
            name in fractions -> Tex.Frac(argument(), argument())
            name == "sqrt" -> {
                skipSpaces()
                val index = if (text.getOrNull(at) == '[') {
                    at++
                    closesIndex = true
                    val row = row()
                    closesIndex = false
                    if (text.getOrNull(at) != ']') throw NotTex()
                    at++
                    row
                } else {
                    null
                }
                Tex.Root(argument(), index)
            }
            name in plainText -> Tex.Sym(rawGroup())
            name == "mathbb" -> Tex.Sym(rawGroup().map { blackboard[it] ?: it.toString() }.joinToString(""))
            name in accents -> Tex.Over(argument(), accents.getValue(name))
            name in functions -> Tex.Sym(name)
            name in ignored -> {
                skipSpaces()
                if (text.getOrNull(at) == '.') {
                    at++
                }
                null
            }
            else -> Tex.Sym(symbols[name] ?: throw NotTex())
        }
    }
}

private fun Tex.isSimple(): Boolean = when (this) {
    is Tex.Sym -> true
    is Tex.Row -> items.size <= 1 && items.all { it.isSimple() }
    else -> false
}

private val italicStyle = SpanStyle(fontStyle = FontStyle.Italic)
private val scriptSize: TextUnit = 0.72.em

/** A formula in a line, as text: a fraction is `a/b`. */
internal fun AnnotatedString.Builder.appendTex(tex: Tex) {
    when (tex) {
        is Tex.Row -> tex.items.forEach { appendTex(it) }
        is Tex.Sym -> if (tex.italic) withStyle(italicStyle) { append(tex.text) } else append(tex.text)
        is Tex.Scripts -> {
            appendTex(tex.base)
            tex.sub?.let { withStyle(SpanStyle(baselineShift = BaselineShift.Subscript, fontSize = scriptSize)) { appendTex(it) } }
            tex.sup?.let { withStyle(SpanStyle(baselineShift = BaselineShift.Superscript, fontSize = scriptSize)) { appendTex(it) } }
        }
        is Tex.Frac -> {
            appendGrouped(tex.num)
            append("/")
            appendGrouped(tex.den)
        }
        is Tex.Root -> {
            tex.index?.let { withStyle(SpanStyle(baselineShift = BaselineShift.Superscript, fontSize = scriptSize)) { appendTex(it) } }
            append("√")
            appendGrouped(tex.body)
        }
        is Tex.Over -> {
            val plain = buildAnnotatedString { appendTex(tex.body) }
            withStyle(italicStyle.takeIf { tex.body.isItalic() } ?: SpanStyle()) {
                plain.text.forEach { append(it); append(tex.mark) }
            }
        }
    }
}

private fun Tex.isItalic(): Boolean = this is Tex.Sym && italic ||
    this is Tex.Row && items.isNotEmpty() && items.all { it.isItalic() }

private fun AnnotatedString.Builder.appendGrouped(tex: Tex) {
    if (tex.isSimple()) {
        appendTex(tex)
    } else {
        append('(')
        appendTex(tex)
        append(')')
    }
}

/** Whether a part of a formula needs more than a line of text. */
private fun Tex.stacks(): Boolean = when (this) {
    is Tex.Frac, is Tex.Root -> true
    is Tex.Row -> items.any { it.stacks() }
    is Tex.Scripts -> base.stacks() || sup?.stacks() == true || sub?.stacks() == true
    is Tex.Over -> false
    is Tex.Sym -> false
}

/** A formula on lines of its own: fractions stack and roots have their bar. */
@Composable
internal fun FormulaView(tex: Tex, color: Color, size: TextUnit, modifier: Modifier = Modifier) {
    if (!tex.stacks()) {
        Text(buildAnnotatedString { appendTex(tex) }, color = color, fontSize = size, modifier = modifier)
        return
    }
    when (tex) {
        is Tex.Row -> Row(modifier, verticalAlignment = Alignment.CenterVertically) {
            tex.items.forEach { FormulaView(it, color, size) }
        }
        is Tex.Frac -> Column(
            modifier.width(IntrinsicSize.Max).padding(horizontal = 2.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            FormulaView(tex.num, color, size * 0.9f)
            Box(Modifier.fillMaxWidth().height(1.dp).background(color))
            FormulaView(tex.den, color, size * 0.9f)
        }
        is Tex.Root -> Row(modifier, verticalAlignment = Alignment.CenterVertically) {
            tex.index?.let { FormulaView(it, color, size * 0.6f) }
            Text("√", color = color, fontSize = size * 1.2f)
            Box(
                Modifier
                    .drawBehind { drawLine(color, Offset(0f, 0f), Offset(this.size.width, 0f), 1.dp.toPx()) }
                    .padding(top = 3.dp),
            ) { FormulaView(tex.body, color, size) }
        }
        is Tex.Scripts -> Row(modifier, verticalAlignment = Alignment.CenterVertically) {
            FormulaView(tex.base, color, size)
            Column {
                tex.sup?.let { FormulaView(it, color, size * 0.7f) }
                tex.sub?.let { FormulaView(it, color, size * 0.7f) }
            }
        }
        else -> Text(buildAnnotatedString { appendTex(tex) }, color = color, fontSize = size, modifier = modifier)
    }
}
