// What is wrong and what helps, in plain words.
import type { Told } from "./app.ts";

const sentence = (text: string) => `${text.charAt(0).toUpperCase()}${text.slice(1)}`;

export interface Words {
  title: string;
  /** What it is. */
  what: string;
  /** What helps, the best first. */
  helps: string;
}

export function wordsOf({ kind, say, port, program, folder }: Told): Words {
  switch (kind) {
    case "port":
      // Its server's file says nothing to anybody.
      if (say.startsWith("Sidegrid Preview "))
        return {
          title: "Sidegrid Preview is using this port",
          what: sentence(say),
          helps: "Close Sidegrid Preview first. Changing ports requires pairing displays again.",
        };
      return say.startsWith("Windows")
        ? {
            title: "Windows reserved Sidegrid's port",
            what: `Your displays and Sidegrid's windows reach it by port ${port}, and Windows isn't making that port available now.`,
            helps: "Select a different port or restart this PC and try again.",
          }
        : {
            title: "Port in use by another app",
            what: `Your displays and Sidegrid's windows reach it by port ${port}, and ${program ?? "another program"} is using that port now.`,
            helps: `Close ${program ?? "that program"} and try again. Or take another port, if you need both.`,
          };
    case "missing":
      return {
        title: "A part of Sidegrid is missing",
        what: `${sentence(say)} Antivirus software may have quarantined it.`,
        helps: "Check your antivirus history or reinstall Sidegrid from a trusted installer.",
      };
    case "folder":
      return {
        title: "Can't access the Sidegrid data folder",
        what: `Your data folder is ${folder}. Windows says: ${say.split(`${folder}: `).pop()}`,
        helps: "Check that the drive is connected and you have permission to open this folder.",
      };
    case "window":
      return {
        title: "Sidegrid's windows can't be shown",
        what: `${sentence(say)} Your displays keep working: this only affects windows on this PC.`,
        helps: "Try again. If that doesn't help, restart the PC: Windows may be updating that engine right now.",
      };
    case "ends":
      return {
        title: "Sidegrid server keeps stopping",
        what: say.startsWith("the server ")
          ? `${sentence(say)} Your displays wait for it.`
          : `Your displays wait for it. The last it said: ${say}`,
        helps: "Retry. If the server stops again, check the log.",
      };
  }
}
