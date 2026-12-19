package com.theodoreonz.lovemap

import android.content.ContentResolver
import android.net.Uri
import java.io.File

/**
 * Android adapter for kg-core's PictureAddress enum (ADR-17).
 * Converts content:// URIs and local file paths into raw bytes.
 */
object PictureStore {
    fun loadFromContentUri(resolver: ContentResolver, uri: String): ByteArray? {
        return resolver.openInputStream(Uri.parse(uri))?.use { it.readBytes() }
    }

    fun loadFromLocalFile(path: String): ByteArray? {
        val file = File(path)
        return if (file.exists()) file.readBytes() else null
    }
}
