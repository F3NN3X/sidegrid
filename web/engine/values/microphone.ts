/**
 * Whether a name is the sound of a microphone, which is open for as long as a page asks for it. In a file it counts only where it is written
 * like that before anything is filled in, as in audio.microphone.{set.input}: whoever reads the file sees that it can open one.
 */
export const isMicrophone = (name: string) => name.startsWith("audio.microphone.");
