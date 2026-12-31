#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""MQTT against an implementation by others, both ways: our client listens to a broker made with
amqtt, plain and over TLS, and a client of amqtt listens to our broker. Needs `pip install amqtt==0.12.2` (MIT, for this
test only), openssl and `cargo build -p stationowl-mqtt --examples`.
"""

import asyncio
import logging
import pathlib
import socket
import subprocess
import sys
import tempfile

import amqtt
from amqtt.broker import Broker
from amqtt.client import MQTTClient
from amqtt.errors import ClientError, ConnectError

ROOT = pathlib.Path(__file__).resolve().parent.parent
TALK = ROOT / "target" / "debug" / "examples" / "talk"
# one, two and three bytes for the length of a packet, and letters beyond ASCII
VALUES = {"station/p1": "12.5", "station/ü/°C": "21,5 °C", "station/json": '{"v":' + "1" * 200 + "}", "station/long": "x" * 20_000}
WAIT = 10


def free():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


async def talk(*args):
    pipe = asyncio.subprocess.PIPE
    return await asyncio.create_subprocess_exec(TALK, *map(str, args), stdin=pipe, stdout=pipe, limit=1 << 20)


async def line(process):
    return (await asyncio.wait_for(process.stdout.readline(), WAIT)).decode().rstrip("\n")


async def listening():
    """Our client hears what a client of others tells a broker of others."""
    port, faults = free(), []
    # nobody without a password; the file of amqtt wants hashes, a plugin of our own does not
    config = {"listeners": {"default": {"type": "tcp", "bind": f"127.0.0.1:{port}"}},
              "plugins": {"amqtt.plugins.authentication.AnonymousAuthPlugin": {"allow_anonymous": True}}}
    broker = Broker(config)
    await broker.start()
    teller = MQTTClient(client_id="teller")
    await teller.connect(f"mqtt://127.0.0.1:{port}/")
    await teller.publish("station/kept", b"7", qos=0, retain=True)
    await asyncio.sleep(0.2)
    ours = await talk("listen", port, "ours", "", "", "station/kept", *VALUES)
    try:
        told = [await line(ours), await line(ours)]
        if told != ["ready, refused []", "kept station/kept 7"]:
            faults.append(f"our client says {told}")
        # QoS 1 of the teller arrives with QoS 0, because no more was asked for
        for qos in (0, 1):
            for topic, value in VALUES.items():
                await teller.publish(topic, value.encode(), qos=qos)
                if (said := await line(ours)) != f"live {topic} {value}":
                    faults.append(f"{topic} is heard as {said[:80]}")
    finally:
        ours.kill()
        await ours.wait()
        await teller.disconnect()
        await broker.shutdown()
    return faults


def certificates(folder):
    """An authority and a certificate for broker.example, made by openssl."""
    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=folder, check=True, capture_output=True)

    new = ("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2")
    openssl(*new, "-keyout", "ca.key", "-out", "ca.pem", "-subj", "/CN=Test authority",
            "-addext", "keyUsage=critical,keyCertSign")
    openssl(*new, "-keyout", "broker.key", "-out", "broker.pem", "-subj", "/CN=broker", "-CA", "ca.pem", "-CAkey", "ca.key",
            "-addext", "subjectAltName=DNS:broker.example,IP:127.0.0.1", "-addext", "basicConstraints=critical,CA:FALSE")


async def secretly():
    """The same over TLS as OpenSSL speaks it, and not with a broker of another name."""
    port, faults = free(), []
    with tempfile.TemporaryDirectory() as folder:
        certificates(folder)
        config = {"listeners": {"default": {"type": "tcp", "bind": f"127.0.0.1:{port}", "ssl": True,
                                            "certfile": f"{folder}/broker.pem", "keyfile": f"{folder}/broker.key"}},
                  "plugins": {"amqtt.plugins.authentication.AnonymousAuthPlugin": {"allow_anonymous": True}}}
        broker = Broker(config)
        await broker.start()

        async def ours(host):
            return await talk("secure", port, f"{folder}/ca.pem", host, "ours", "", "", *VALUES)

        good, wrong = await ours("broker.example"), await ours("other.example")
        teller = MQTTClient(client_id="teller", config={"reconnect_retries": 0})
        try:
            if (said := await line(wrong)) != "the certificate of the broker is not for other.example, but for broker.example, 127.0.0.1":
                faults.append(f"a wrong name: {said}")
            if (said := await line(good)) != "ready, refused []":
                faults.append(f"over TLS our client says {said}")
            await teller.connect(f"mqtts://127.0.0.1:{port}/", cafile=f"{folder}/ca.pem")
            for topic, value in VALUES.items():
                await teller.publish(topic, value.encode(), qos=0)
                if (said := await line(good)) != f"live {topic} {value}":
                    faults.append(f"{topic} is heard over TLS as {said[:80]}")
        finally:
            for one in (good, wrong):
                if one.returncode is None:
                    one.kill()
                await one.wait()
            await teller.disconnect()
            await broker.shutdown()
    return faults


async def telling():
    """A client of others hears what our broker is told to say, and nobody else can say anything."""
    port, faults = free(), []
    ours = await talk("serve", port, "reader", "secret word")

    async def say(topic, value):
        ours.stdin.write(f"{topic} {value}\n".encode())
        await ours.stdin.drain()

    def client():
        return MQTTClient(client_id="theirs", config={"auto_reconnect": False, "reconnect_retries": 0})

    try:
        if await line(ours) != "ready":
            return ["our broker did not start"]
        await say("!station/kept", "7")
        wrong = client()
        try:
            await asyncio.wait_for(wrong.connect(f"mqtt://reader:wrong@127.0.0.1:{port}/"), WAIT)
            faults.append("a wrong password opens our broker")
        except (ConnectError, ClientError):
            pass
        theirs = client()
        await theirs.connect(f"mqtt://reader:secret%20word@127.0.0.1:{port}/")
        granted = await theirs.subscribe([("station/kept", 0), *((topic, 1) for topic in VALUES), ("station/#", 0)])
        if granted != [0] * (1 + len(VALUES)) + [0x80]:
            faults.append(f"our broker grants {granted}")
        for topic, value in [("station/kept", "7"), *VALUES.items()]:
            if topic != "station/kept":
                await say(topic, value)
            heard = await theirs.deliver_message(timeout_duration=WAIT)
            packet = heard.publish_packet
            kept = topic == "station/kept"
            if (packet.variable_header.topic_name, packet.payload.data.decode(), packet.retain_flag) != (topic, value, kept):
                faults.append(f"{topic} is heard as {packet.variable_header.topic_name}")
        await theirs.ping()
        await theirs.disconnect()
    finally:
        ours.kill()
        await ours.wait()
    return faults


async def main():
    logging.disable(logging.CRITICAL)
    faults = await listening() + await secretly() + await telling()
    if faults:
        sys.exit("mqtt: " + "\n".join(faults))
    print(f"mqtt: ok ({2 * len(VALUES) + 1} values from the broker of amqtt {amqtt.__version__}, {len(VALUES)} of them over TLS again, {len(VALUES) + 1} from ours to its client)")


if __name__ == "__main__":
    asyncio.run(main())
