use std::time::Duration;

use tokio::time::{Instant, interval};

use crate::{
    omada::{Omada, OmadaError, OmadaLogin},
    server::SharedPortal,
};

const ROUND_EVERY: Duration = Duration::from_secs(5);
const RETRY_LOGIN_AFTER: Duration = Duration::from_secs(60);

async fn one_round(
    portal: &SharedPortal,
    omada: &Omada,
    passed: Duration,
) -> Result<(), OmadaError> {
    let online = omada.online().await?;
    let passes = omada.passes().await?;

    let work = {
        let mut p = portal.lock().unwrap();
        p.note_online(&online, passed);
        p.door_work(&passes)
    };

    for pass_id in work.close {
        match omada.close(&pass_id).await {
            Ok(()) => println!("omada: closed {pass_id}"),
            Err(err) => eprintln!("omada close failed for {pass_id}: {err}"),
        }
    }

    for opening in work.open {
        let mac = &opening.device.client_mac;
        match omada.open(&opening).await {
            Ok(()) => println!("omada: opened {mac}"),
            Err(err) => eprintln!("omada open failed for {mac}: {err}"),
        }
    }

    Ok(())
}

pub async fn run_door(portal: SharedPortal, login: OmadaLogin) {
    loop {
        let omada = match Omada::log_in(&login).await {
            Ok(omada) => {
                println!("omada: logged in");
                omada
            }
            Err(err) => {
                eprintln!("omada login failed: {err}");
                tokio::time::sleep(RETRY_LOGIN_AFTER).await;
                continue;
            }
        };

        let mut every = interval(ROUND_EVERY);
        every.tick().await;
        let mut last = Instant::now();
        loop {
            every.tick().await;
            let now = Instant::now();
            let passed = now - last;
            last = now;

            if let Err(err) = one_round(&portal, &omada, passed).await {
                eprintln!("omada round failed: {err}");
                break;
            }
        }
    }
}
