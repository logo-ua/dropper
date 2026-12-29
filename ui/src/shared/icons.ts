import folder from '@phosphor-icons/core/assets/bold/folder-simple-bold.svg?raw'
import down from '@phosphor-icons/core/assets/bold/arrow-down-bold.svg?raw'
import up from '@phosphor-icons/core/assets/bold/arrow-up-bold.svg?raw'
import check from '@phosphor-icons/core/assets/bold/check-bold.svg?raw'
import x from '@phosphor-icons/core/assets/bold/x-bold.svg?raw'
import alert from '@phosphor-icons/core/assets/bold/exclamation-mark-bold.svg?raw'
import code from '@phosphor-icons/core/assets/bold/qr-code-bold.svg?raw'
import dots from '@phosphor-icons/core/assets/bold/dots-three-vertical-bold.svg?raw'
import share from '@phosphor-icons/core/assets/bold/export-bold.svg?raw'
import wifi from '@phosphor-icons/core/assets/bold/wifi-slash-bold.svg?raw'
import phone from '@phosphor-icons/core/assets/fill/device-mobile-fill.svg?raw'
import packed from '@phosphor-icons/core/assets/regular/folder-simple.svg?raw'
import video from '@phosphor-icons/core/assets/regular/film-strip.svg?raw'
import audio from '@phosphor-icons/core/assets/regular/music-notes.svg?raw'
import image from '@phosphor-icons/core/assets/regular/image.svg?raw'
import archive from '@phosphor-icons/core/assets/regular/file-zip.svg?raw'
import disk from '@phosphor-icons/core/assets/regular/disc.svg?raw'
import app from '@phosphor-icons/core/assets/regular/app-window.svg?raw'
import book from '@phosphor-icons/core/assets/regular/file-text.svg?raw'
import other from '@phosphor-icons/core/assets/regular/file.svg?raw'

export const icons = {
  folder, down, up, check, x, alert, code, dots, share, wifi, phone,
  packed, video, audio, image, archive, disk, app, book, other,
}
export type IconName = keyof typeof icons

/** The glyph for what the computer calls "kind". */
export const glyph = (kind: string): IconName => (kind === 'folder' ? 'packed' : kind in icons ? (kind as IconName) : 'other')
