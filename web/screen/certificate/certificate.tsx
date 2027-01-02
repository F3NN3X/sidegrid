// /certificate: where a device gets the certificate when nobody can bring it the file. Whoever is in between can change all of this page, so it
// shows no fingerprint: the device and Studio each show their own.
import { useEffect, useState } from "react";
import { isTrusted, securePlace } from "../secure.ts";
import "./certificate.css";

const FILE = "/certificate.crt";
const LOOK = 5000;

const DEVICES = [
  {
    title: "iPhone and iPad",
    steps: [
      "Open the certificate in Safari and allow the profile.",
      "Within 8 minutes, install it in Settings, under Profile Downloaded.",
      "Compare the fingerprint now, before the next step: in Settings › General › VPN & Device Management, open the profile, then More Details.",
      "Only if it is the same, turn the certificate on in Settings › General › About › Certificate Trust Settings.",
    ],
  },
  {
    title: "Android, with Chrome",
    steps: [
      "Save the certificate.",
      "In the device's settings, search for “CA certificate” and choose the file. Android may ask you to set a screen lock.",
      "Compare the fingerprint at once, in the details of the certificate under User credentials.",
    ],
  },
  {
    title: "Windows",
    steps: ["Windows doesn't show this fingerprint. Use the file from Studio, and don't install the one from here."],
  },
];

/** Undefined until it is known. */
function useCertificate() {
  const [isOn, setOn] = useState<boolean>();
  const [isThere, setThere] = useState(false);
  useEffect(() => {
    let isOver = false;
    const look = async () => {
      const on = await fetch(FILE, { cache: "no-store" }).then(
        ({ ok }) => ok,
        () => undefined,
      );
      const there = on === true && (await isTrusted());
      if (isOver) return;
      if (on !== undefined) setOn(on);
      setThere(there);
    };
    void look();
    // Somebody installs it meanwhile, and comes back.
    const timer = setInterval(() => !document.hidden && void look(), LOOK);
    return () => {
      isOver = true;
      clearInterval(timer);
    };
  }, []);
  return { isOn, isThere };
}

export default function Certificate() {
  const { isOn, isThere } = useCertificate();
  if (isOn === undefined) return null;
  if (!isOn)
    return (
      <main className="certificate">
        <p>There is no certificate. On the PC, turn on Secure connection (https) in Sidegrid › Settings › Network.</p>
      </main>
    );
  if (isThere)
    return (
      <main className="certificate">
        <h1>This device trusts the certificate</h1>
        <p>Its displays go to the secure address by themselves.</p>
        <a href={`${securePlace()}/`}>Open Sidegrid</a>
      </main>
    );
  return (
    <main className="certificate">
      <h1>Sidegrid's certificate</h1>
      <p className="warning">
        Somebody in your network could have swapped this page and the file. A false certificate lets them read all that
        this device does on the internet, also with your bank. It is safer to save the file in Studio and bring it here
        yourself. If you go on, compare the SHA-256 fingerprint that this device shows for the certificate with the one
        in Studio, under Settings › Network. If they differ, remove it from this device at once. If the device doesn't
        show this fingerprint, don't trust the certificate. Remove it and use the file from Studio.
      </p>
      <a href={FILE}>Get the certificate</a>
      {DEVICES.map(({ title, steps }) => (
        <section key={title}>
          <h2>{title}</h2>
          <ol>
            {steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
        </section>
      ))}
    </main>
  );
}
