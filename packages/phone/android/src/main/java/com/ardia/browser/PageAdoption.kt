package com.ardia.browser

fun DevelopmentWebViewEngine.adopt(id: String, newId: String): Page? {
    val page = roster.page(id)?.takeIf { it.isLive } ?: return null
    if (!roster.rename(id, newId)) return null
    mediaKeeper.forget(id)
    mediaAway.forgot(id)
    inUse.renamed(id, newId)
    page.renamed(newId)
    return page
}
