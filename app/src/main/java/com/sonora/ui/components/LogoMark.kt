package com.sonora.ui.components

import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.vector.PathParser

/**
 * The Sonora mark as path data in the launcher icon's 108 by 108 space,
 * the same shape as res/drawable/ic_launcher_foreground.xml, for drawing it
 * at any size (the opening animation zooms into it).
 */
internal const val MARK_VIEWPORT = 108f

internal val MARK_PATH_DATA: String =
    "M85.66,28.51C73.27,27.76 61.13,29.37 51.14,35.14C31.64,42.34 46.78,58.28 60.29,58.69C47.35,58.46 32.70,58.92 25.77,46.80C27.02,43.97 29.32,41.57 31.26,39.03C33.15,36.63 35.36,34.36 37.20,31.94C43.55,28.11 50.76,26.35 58.46,25.77C67.91,25.75 76.67,27.41 85.66,28.51ZM22.34,79.49C34.73,80.24 46.87,78.63 56.86,72.86C76.36,65.66 61.22,49.72 47.71,49.31C60.65,49.54 75.30,49.08 82.23,61.20C80.98,64.03 78.68,66.43 76.74,68.97C74.85,71.37 72.64,73.64 70.80,76.06C64.45,79.89 57.24,81.65 49.54,82.23C40.09,82.25 31.33,80.59 22.34,79.49Z"

/** The mark as a [Path] in [MARK_VIEWPORT] units. */
internal fun markPath(): Path = PathParser().parsePathString(MARK_PATH_DATA).toPath()
