import { Note } from "../../../ui/note.tsx";
import type { Touchscreen } from "./steps.ts";
import styles from "./touch.module.css";

const ZADIG = "https://zadig.akeo.ie/";

/** What it calls itself. Many call themselves nothing. */
export const nameOf = ({ title }: Pick<Touchscreen, "title">) => title ?? "Touchscreen";
/** Its numbers, as Zadig shows them. */
export const idOf = ({ usb }: Pick<Touchscreen, "usb">) => usb.replace(":", " ");

/** The socket, as the end of where Windows has it: it tells two of the same make apart. */
export const socketOf = ({ port }: Pick<Touchscreen, "port">) => port.slice(port.lastIndexOf("-") + 1);

/** Windows has it as several parts, and Zadig lists each of them with the same ID. Only the whole of it is of use. */
const isSeveral = ({ driver, part }: Touchscreen) => part === true || driver?.toLowerCase() === "usbccgp";

/** How a touchscreen gets the driver that lets Sidegrid read it. The user does it: Sidegrid installs none, and fetches none. */
export function Driver({ touchscreen }: { touchscreen: Touchscreen }) {
  const id = <code>{idOf(touchscreen)}</code>;
  const several = isSeveral(touchscreen);
  return (
    <>
      <Note kind="alert">
        <div className={styles.note}>
          <b>Only choose the device with the USB ID {id}.</b>
          <span>If you choose any other device, such as a keyboard or mouse, it will stop working.</span>
        </div>
      </Note>
      <p className={styles.lead}>
        {!touchscreen.part &&
          `“${nameOf(touchscreen)}” has Windows' own driver (${touchscreen.driver ?? "its name isn't known"}), and with that only Windows can read it. `}
        The free program Zadig gives it the driver WinUSB. Windows itself then no longer receives its touches. You can
        restore the Windows driver here at any time.
      </p>
      <ol className={styles.steps}>
        <li>
          Get Zadig from its own page,{" "}
          <a href={ZADIG} target="_blank" rel="noreferrer">
            zadig.akeo.ie
          </a>
          , and start it. Windows asks whether it may make changes: answer Yes.
        </li>
        <li>
          In its menu <b>Options</b>, turn on <b>List All Devices</b>.
          {several && (
            <>
              {" "}
              Then turn <b>off</b> <b>Ignore Hubs or Composite Parents</b> in the same menu.
            </>
          )}
        </li>
        {several ? (
          <li>
            This touchscreen is in the long list several times, each time with the USB ID {id}. Choose the one with{" "}
            <b>(Composite Parent)</b> behind its name. Choose none with “(Interface 0)”, “(Interface 1)” and so on: with
            those Sidegrid can't read it.
          </li>
        ) : (
          <li>
            In the long list at the top, choose the one whose <b>USB ID</b> below it is {id}. It is probably called “
            {nameOf(touchscreen)}”. The name can be another one, and the ID can't.
          </li>
        )}
        <li>
          Right of the green arrow, choose <b>WinUSB</b>.
        </li>
        <li>
          Look at the <b>USB ID</b> again, then select <b>Replace Driver</b>. This can take a few minutes.
        </li>
      </ol>
      {several && (
        <p className={styles.lead}>
          All else that the touchscreen does in Windows, such as its pen or its keys, then stops too.
        </p>
      )}
      <p className={styles.lead}>
        If another device stops working, it got the driver by mistake. A keyboard or a mouse is noticed here, and can be
        given back with a button. Any other one you give back in Windows' <b>Device Manager</b>: find it under{" "}
        <b>Universal Serial Bus devices</b>, open its menu, choose <b>Uninstall device</b>, and turn on the box that
        removes its driver too. Then unplug it, and plug it in again.
      </p>
      <Note>
        When a touch moves the mouse pointer, but on another monitor, it needs no other driver. In Windows, search for
        “Calibrate the screen for pen or touch input”, open it, and press Setup.
      </Note>
    </>
  );
}
