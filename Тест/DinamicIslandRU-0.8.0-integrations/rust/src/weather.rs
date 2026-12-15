//! Open-Meteo weather lookup. Requests run on a worker thread and never block the UI.

use std::{
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default)]
pub struct WeatherSnapshot {
    pub city: String,
    pub condition: String,
    pub temperature: String,
    pub status: String,
}

pub fn start_weather_service(
    initial_city: String,
) -> (Arc<Mutex<WeatherSnapshot>>, mpsc::Sender<String>) {
    let shared = Arc::new(Mutex::new(WeatherSnapshot {
        city: if initial_city.trim().is_empty() { "Город не выбран".to_owned() } else { initial_city.clone() },
        condition: if initial_city.trim().is_empty() { "Укажите город в настройках".to_owned() } else { "Загрузка погоды…".to_owned() },
        temperature: "—".to_owned(),
        status: if initial_city.trim().is_empty() { "Ожидает выбора города".to_owned() } else { "Запрос погоды выполняется".to_owned() },
    }));
    let (sender, receiver) = mpsc::channel::<String>();
    let output = Arc::clone(&shared);

    thread::spawn(move || {
        let mut city = initial_city.trim().to_owned();
        let mut next_refresh = Instant::now();

        loop {
            if city.is_empty() {
                match receiver.recv_timeout(Duration::from_secs(60)) {
                    Ok(next_city) => {
                        city = next_city.trim().to_owned();
                        if let Ok(mut state) = output.lock() {
                            state.city = if city.is_empty() { "Город не выбран".to_owned() } else { city.clone() };
                            state.condition = if city.is_empty() { "Укажите город в настройках".to_owned() } else { "Загрузка погоды…".to_owned() };
                            state.temperature = "—".to_owned();
                            state.status = if city.is_empty() { "Ожидает выбора города".to_owned() } else { "Запрос погоды выполняется".to_owned() };
                        }
                        next_refresh = Instant::now();
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }

            if !city.is_empty() && Instant::now() >= next_refresh {
                let result = fetch_weather(&city);
                if let Ok(mut state) = output.lock() {
                    match result {
                        Ok(weather) => *state = weather,
                        Err(error) => {
                            state.city = city.clone();
                            state.condition = "Нет данных о погоде".to_owned();
                            state.temperature = "—".to_owned();
                            state.status = error;
                        }
                    }
                }
                next_refresh = Instant::now() + Duration::from_secs(30 * 60);
            }

            match receiver.recv_timeout(Duration::from_secs(10)) {
                Ok(next_city) => {
                    city = next_city.trim().to_owned();
                    if let Ok(mut state) = output.lock() {
                        state.city = if city.is_empty() { "Город не выбран".to_owned() } else { city.clone() };
                        state.condition = if city.is_empty() { "Укажите город в настройках".to_owned() } else { "Загрузка погоды…".to_owned() };
                        state.temperature = "—".to_owned();
                        state.status = if city.is_empty() { "Ожидает выбора города".to_owned() } else { "Запрос погоды выполняется".to_owned() };
                    }
                    next_refresh = Instant::now();
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    (shared, sender)
}

fn fetch_weather(city: &str) -> Result<WeatherSnapshot, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("DynamicIslandRU/0.4")
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| format!("Не удалось создать HTTP-клиент: {error}"))?;

    let geocoding: serde_json::Value = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", city), ("count", "1"), ("language", "ru"), ("format", "json")])
        .send()
        .map_err(|error| format!("Ошибка поиска города: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Сервис геокодирования ответил ошибкой: {error}"))?
        .json()
        .map_err(|error| format!("Некорректный ответ геокодирования: {error}"))?;

    let place = geocoding["results"].as_array()
        .and_then(|items| items.first())
        .ok_or_else(|| format!("Город «{city}» не найден"))?;
    let latitude = place["latitude"].as_f64().ok_or_else(|| "В ответе нет широты города".to_owned())?;
    let longitude = place["longitude"].as_f64().ok_or_else(|| "В ответе нет долготы города".to_owned())?;
    let resolved_city = place["name"].as_str().unwrap_or(city);
    let country = place["country"].as_str().unwrap_or("");
    let display_city = if country.is_empty() { resolved_city.to_owned() } else { format!("{resolved_city}, {country}") };

    let forecast: serde_json::Value = client
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[
            ("latitude", latitude.to_string()),
            ("longitude", longitude.to_string()),
            ("current", "temperature_2m,weather_code".to_owned()),
            ("timezone", "auto".to_owned()),
        ])
        .send()
        .map_err(|error| format!("Ошибка получения прогноза: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Сервис погоды ответил ошибкой: {error}"))?
        .json()
        .map_err(|error| format!("Некорректный ответ погоды: {error}"))?;

    let current = &forecast["current"];
    let temperature = current["temperature_2m"].as_f64()
        .map(|value| format!("{value:+.0} °C"))
        .ok_or_else(|| "В ответе погоды нет температуры".to_owned())?;
    let code = current["weather_code"].as_i64().unwrap_or(-1);
    Ok(WeatherSnapshot {
        city: display_city,
        condition: weather_code_description(code).to_owned(),
        temperature,
        status: "Погода обновлена · Open-Meteo".to_owned(),
    })
}

fn weather_code_description(code: i64) -> &'static str {
    match code {
        0 => "Ясно",
        1 => "Преимущественно ясно",
        2 => "Переменная облачность",
        3 => "Пасмурно",
        45 | 48 => "Туман",
        51 | 53 | 55 => "Морось",
        56 | 57 => "Ледяная морось",
        61 | 63 | 65 => "Дождь",
        66 | 67 => "Ледяной дождь",
        71 | 73 | 75 | 77 => "Снег",
        80 | 81 | 82 => "Ливень",
        85 | 86 => "Снегопад",
        95 => "Гроза",
        96 | 99 => "Гроза с градом",
        _ => "Погодные условия неизвестны",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_codes_have_russian_descriptions() {
        assert_eq!(weather_code_description(0), "Ясно");
        assert_eq!(weather_code_description(61), "Дождь");
        assert_eq!(weather_code_description(95), "Гроза");
        assert_eq!(weather_code_description(-1), "Погодные условия неизвестны");
    }
}
