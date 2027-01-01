package com.uesteibar.ortzi

import org.junit.Assert.assertEquals
import org.junit.Test

/** What a picture goes up as, and how many files a message takes. */
class PictureRulesTest {

    private fun plan(
        source: PickSource,
        mimeType: String,
        width: Int,
        height: Int,
        name: String = "picture",
        animated: Boolean = false,
    ) = PictureRules.plan(source, name, mimeType, width, height, animated)

    @Test
    fun aLargePhotoIsScaledToItsLongSide() {
        for (source in listOf(PickSource.PHOTOS, PickSource.CAMERA)) {
            assertEquals(
                PicturePlan.Convert(2560, 1920, mayKeepTransparency = false),
                plan(source, "image/jpeg", 8000, 6000),
            )
            assertEquals(
                PicturePlan.Convert(1180, 2560, mayKeepTransparency = true),
                plan(source, "image/png", 1440, 3124),
            )
        }
    }

    @Test
    fun aPhotoWithinTheLimitGoesAsItIs() {
        assertEquals(PicturePlan.Keep, plan(PickSource.PHOTOS, "image/jpeg", 2560, 1200))
        assertEquals(PicturePlan.Keep, plan(PickSource.CAMERA, "image/png", 100, 2560))
    }

    @Test
    fun aGifAndAnAnimatedPictureAreNeverTouched() {
        assertEquals(PicturePlan.Keep, plan(PickSource.PHOTOS, "image/gif", 4000, 4000))
        assertEquals(PicturePlan.Keep, plan(PickSource.PHOTOS, "image/webp", 4000, 4000, animated = true))
        assertEquals(PicturePlan.Keep, plan(PickSource.FILES, "image/heif-sequence", 4000, 4000, name = "a.heif"))
    }

    @Test
    fun aFileThatIsNotAPhotoGoesUnchangedFromFiles() {
        assertEquals(PicturePlan.Keep, plan(PickSource.FILES, "image/jpeg", 8000, 6000))
        assertEquals(PicturePlan.Keep, plan(PickSource.FILES, "image/png", 8000, 6000))
        assertEquals(PicturePlan.Keep, plan(PickSource.PHOTOS, "application/pdf", 8000, 6000))
    }

    @Test
    fun heicBecomesJpegFromEverySource() {
        for (source in PickSource.entries) {
            for (mime in listOf("image/heic", "image/heif", "IMAGE/HEIC")) {
                assertEquals(
                    PicturePlan.Convert(1200, 900, mayKeepTransparency = false),
                    plan(source, mime, 1200, 900, name = "IMG_1.heic"),
                )
            }
        }
        // A provider that does not know the type still names the file.
        assertEquals(
            PicturePlan.Convert(2560, 1920, mayKeepTransparency = false),
            plan(PickSource.FILES, "application/octet-stream", 4032, 3024, name = "IMG_2.HEIF"),
        )
    }

    @Test
    fun aConvertedPictureSaysWhatItIs() {
        assertEquals("IMG_1.jpg", PictureRules.convertedName("IMG_1.heic", PictureRules.JPEG))
        assertEquals("shot.jpg", PictureRules.convertedName("shot.png", PictureRules.JPEG))
        assertEquals("shot.png", PictureRules.convertedName("shot.webp", PictureRules.PNG))
        assertEquals("a.b.jpg", PictureRules.convertedName("a.b.heif", PictureRules.JPEG))
        assertEquals("1000000123.jpg", PictureRules.convertedName("1000000123", PictureRules.JPEG))
        // The name already says it.
        assertEquals("IMG_3.JPEG", PictureRules.convertedName("IMG_3.JPEG", PictureRules.JPEG))
        assertEquals("shot.png", PictureRules.convertedName("shot.png", PictureRules.PNG))
    }

    @Test
    fun aMessageTakesTenFiles() {
        val held = (1..8).toList()

        assertEquals(Capped(held + listOf(9, 10), dropped = false), PictureRules.capped(held, listOf(9, 10)))
        assertEquals(Capped(held + listOf(9, 10), dropped = true), PictureRules.capped(held, listOf(9, 10, 11)))
        assertEquals(Capped((1..10).toList(), dropped = true), PictureRules.capped(emptyList<Int>(), (1..12).toList()))
        assertEquals(2, PictureRules.roomLeft(8))
        assertEquals(0, PictureRules.roomLeft(10))
        assertEquals("A message takes at most 10 files", PictureRules.TOO_MANY_FILES)
    }
}
