package io.seshreel.mobile.data.repo

import android.database.Cursor

internal fun Cursor.getStringOrNull(index: Int): String? = if (isNull(index)) null else getString(index)
