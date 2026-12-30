package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class UpdatesTest {

    @Test
    fun parseAndroidTag_acceptsOnlyAndroidSemverTagsAndIgnoresDesktopAndBadTags() {
        assertEquals(SemVer(0, 2, 0), UpdatePolicy.parseAndroidTag("android-v0.2.0"))
        assertEquals(SemVer(1, 12, 3), UpdatePolicy.parseAndroidTag("android-v1.12.3"))

        assertNull(UpdatePolicy.parseAndroidTag("desktop-v9.9.9"))
        assertNull(UpdatePolicy.parseAndroidTag("v1.2.3"))
        assertNull(UpdatePolicy.parseAndroidTag("android-v1.2"))
        assertNull(UpdatePolicy.parseAndroidTag("android-v1.2.3-beta.1"))
        assertNull(UpdatePolicy.parseAndroidTag("android-vnext"))
        assertNull(UpdatePolicy.parseAndroidTag(""))
    }

    @Test
    fun selectNewestUpdate_picksHighestNewerAndroidReleaseAndIgnoresDesktopDraftPrereleaseAndMissingApk() {
        val releasesJson = """
            [
              {
                "tag_name": "desktop-v9.0.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                  { "name": "Ortzi-9.0.0.apk", "browser_download_url": "https://example.invalid/desktop.apk" }
                ]
              },
              {
                "tag_name": "android-v5.0.0",
                "draft": true,
                "prerelease": false,
                "assets": [
                  { "name": "Ortzi-5.0.0.apk", "browser_download_url": "https://example.invalid/draft.apk" }
                ]
              },
              {
                "tag_name": "android-v4.0.0",
                "draft": false,
                "prerelease": true,
                "assets": [
                  { "name": "Ortzi-4.0.0.apk", "browser_download_url": "https://example.invalid/pre.apk" }
                ]
              },
              {
                "tag_name": "android-v3.0.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                  { "name": "changelog.json", "browser_download_url": "https://example.invalid/cl3.json" }
                ]
              },
              {
                "tag_name": "android-v0.3.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                  { "name": "Ortzi-0.3.0.apk", "browser_download_url": "https://example.invalid/0.3.0.apk" },
                  { "name": "changelog.json", "browser_download_url": "https://example.invalid/cl03.json" }
                ]
              },
              {
                "tag_name": "android-v0.4.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                  { "name": "Ortzi-0.4.0.apk", "browser_download_url": "https://example.invalid/0.4.0.apk" },
                  { "name": "changelog.json", "browser_download_url": "https://example.invalid/cl04.json" }
                ]
              },
              {
                "tag_name": "android-v0.2.0",
                "draft": false,
                "prerelease": false,
                "assets": [
                  { "name": "Ortzi-0.2.0.apk", "browser_download_url": "https://example.invalid/0.2.0.apk" }
                ]
              }
            ]
        """.trimIndent()

        val parsed = UpdatePolicy.parseGitHubReleases(releasesJson)
        val picked = UpdatePolicy.selectNewestUpdate(parsed, installedVersionName = "0.2.0")
        assertNotNull(picked)
        assertEquals(SemVer(0, 4, 0), picked!!.version)
        assertEquals("android-v0.4.0", picked.tagName)
        assertEquals("https://example.invalid/0.4.0.apk", picked.apkUrl)
        assertEquals("https://example.invalid/cl04.json", picked.changelogUrl)

        // Already on newest release -> null
        assertNull(UpdatePolicy.selectNewestUpdate(parsed, installedVersionName = "0.4.0"))
        assertNull(UpdatePolicy.selectNewestUpdate(parsed, installedVersionName = "0.5.0"))
    }

    @Test
    fun notesBetween_selectsEveryVersionBetweenInstalledAndTarget() {
        val changelogJson = """
            {
              "releases": [
                { "version": "0.5.0", "date": "2027-01-10", "changes": [{ "title": "Future", "text": "Not yet." }] },
                { "version": "0.4.0", "date": "2027-01-05", "changes": [{ "title": "Stop tasks", "text": "Stop from tray." }] },
                { "version": "0.3.0", "date": "2027-01-02", "changes": [{ "title": "Silent turns", "text": "Quiet receipt." }] },
                { "version": "0.2.0", "date": "2026-12-30", "changes": [{ "title": "Voice", "text": "Already installed." }] }
              ]
            }
        """.trimIndent()

        val all = UpdatePolicy.parseChangelog(changelogJson)
        val between = UpdatePolicy.notesBetween(all, installedVersionName = "0.2.0", targetVersion = SemVer(0, 4, 0))
        assertEquals(listOf("0.4.0", "0.3.0"), between.map { it.version })
        assertEquals("Stop tasks", between[0].changes[0].title)
        assertEquals("Silent turns", between[1].changes[0].title)
    }

    @Test
    fun whatsNewAfterUpdate_triggersOnlyWhenVersionIncreased() {
        val bundled = listOf(
            ChangelogRelease(
                version = "0.3.0",
                date = "2027-01-02",
                changes = listOf(ChangelogEntry("New feature", "Details here.")),
            ),
            ChangelogRelease(
                version = "0.2.0",
                date = "2026-12-30",
                changes = listOf(ChangelogEntry("Older", "Old details.")),
            ),
        )

        // Fresh install: do not pop What's new
        assertNull(UpdatePolicy.whatsNewAfterUpdate(null, "0.3.0", bundled))
        // Same version: do not pop
        assertNull(UpdatePolicy.whatsNewAfterUpdate("0.3.0", "0.3.0", bundled))
        // Downgrade: do not pop
        assertNull(UpdatePolicy.whatsNewAfterUpdate("0.4.0", "0.3.0", bundled))
        // Upgraded 0.2.0 -> 0.3.0: show notes of 0.3.0 only
        val notes = UpdatePolicy.whatsNewAfterUpdate("0.2.0", "0.3.0", bundled)
        assertNotNull(notes)
        assertEquals(listOf("0.3.0"), notes!!.map { it.version })
    }
}
