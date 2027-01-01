package com.uesteibar.ortzi

import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import android.widget.TextView

/** Presses [label] in the system's floating text toolbar, if one of the app's windows shows it. */
fun clickSystemAction(label: String): Boolean {
    fun find(view: View): View? = when {
        view is TextView && view.text.toString().equals(label, ignoreCase = true) -> view
        view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it)) }
        else -> null
    }
    var target = WindowInspector.getGlobalWindowViews().firstNotNullOfOrNull(::find)
    while (target != null && !target.isClickable) target = target.parent as? View
    return target?.performClick() == true
}
