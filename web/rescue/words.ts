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
          title: "Sidegrid Preview has Sidegrid's port",
          what: sentence(say),
          helps: "Don't take another port for this: every display would have to be let in again.",
        };
      return say.startsWith("Windows")
        ? {
            title: "Windows keeps Sidegrid's port for itself",
            what: `Your displays and Sidegrid's windows reach it by port ${port}, and Windows doesn't give that one out now.`,
            helps: "Take another port. After a restart of the PC this one can be free again too.",
          }
        : {
            title: "Another program has Sidegrid's port",
            what: `Your displays and Sidegrid's windows reach it by port ${port}, and ${program ?? "another program"} has that one now.`,
            helps: `Close ${program ?? "that program"} and try again. Or take another port, if you need both.`,
          };
    case "missing":
      return {
        title: "A part of Sidegrid is missing",
        what: `${sentence(say)} A virus scanner can have put it away.`,
        helps:
          "Look there first, and let the file come back. Or install Sidegrid again, over this one. Your screens and settings stay.",
      };
    case "folder":
      return {
        title: "Sidegrid can't use its folder",
        what: `Everything of yours is in ${folder}. Windows says: ${say.split(`${folder}: `).pop()}`,
        helps: "Look whether that drive is there, and whether Windows lets you open the folder. Then try again.",
      };
    case "window":
      return {
        title: "Sidegrid's windows can't be shown",
        what: `${sentence(say)} Your displays go on: this is only about the windows on this PC.`,
        helps: "Try again. If that doesn't help, restart the PC: Windows may be updating that engine right now.",
      };
    case "ends":
      return {
        title: "Sidegrid's server doesn't stay",
        what: say.startsWith("the server ")
          ? `${sentence(say)} Your displays wait for it.`
          : `Your displays wait for it. The last it said: ${say}`,
        helps: "Try again first. If it is as before, the log says more.",
      };
  }
}
