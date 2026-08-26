use crate::models::Selection;
use arboard::Clipboard;
use std::cell::RefCell;
use std::rc::Rc;
pub fn copy_selection(selection: &Selection, data: &[u8]) -> Result<(), arboard::Error> {
    if let Some((l, r)) = selection.range() {
        let bytes = &data[l..r];
        // Формируем строку: каждый байт в виде двух шестнадцатеричных цифр
        let hex_string: String = bytes
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(" ");
        let mut clipboard = Clipboard::new()?;
        clipboard.set_text(hex_string)?;
    }
    Ok(())
}

use crate::logger::Logger;

pub fn paste_clipboard(
    selection: &Selection,
    cursor_pos: &mut usize,
    data: &mut Vec<u8>,
    logger: &mut Rc<RefCell<Logger>>,
) -> Result<(), arboard::Error> {
    let mut clipboard = Clipboard::new()?;
    let mut logger_guard = logger.borrow_mut();

    let text = match clipboard.get_text() {
        Ok(t) => t,
        Err(e) => {
            logger_guard.add_system_log(&format!("Ошибка чтения буфера обмена: {}", e), 3);
            return Ok(());
        }
    };

    let paste_bytes = parse_paste_text(&text);
    if paste_bytes.is_empty() {
        logger_guard.add_system_log("Нет данных для вставки (ожидается hex-строка)", 3);
        return Ok(());
    }

    let pos = *cursor_pos;

    if let Some((l, r)) = selection.range() {
        // ==========================================
        // СЛУЧАЙ 1: ЕСТЬ ВЫДЕЛЕНИЕ → ЗАМЕНА
        // ==========================================
        if l > data.len() || r > data.len() || l > r {
            logger_guard.add_system_log(
                &format!(
                    "Индексы выделения некорректны: l={}, r={}, len={}",
                    l,
                    r,
                    data.len()
                ),
                3,
            );
            return Ok(());
        }

        // Заменяем выделенный диапазон на данные из буфера
        data.splice(l..r, paste_bytes.iter().cloned());

        // Курсор ставим на начало вставленных данных
        *cursor_pos = l;

        logger_guard.add_user_log(
            &format!(
                "Заменено {} байт (позиции {}..{}) на {} байт из буфера",
                r - l,
                l,
                r,
                paste_bytes.len()
            ),
            3,
        );
    } else {
        // ==========================================
        // СЛУЧАЙ 2: НЕТ ВЫДЕЛЕНИЯ → ВСТАВКА ВПРАВО ОТ КУРСОРА
        // ==========================================
        if pos > data.len() {
            logger_guard.add_system_log(
                &format!("cursor_pos {} больше длины данных {}", pos, data.len()),
                3,
            );
            return Ok(());
        }

        // Вставляем ПОСЛЕ текущего байта (вправо от курсора)
        // Если курсор в самом конце файла — просто добавляем в конец
        let insert_pos = if pos < data.len() { pos + 1 } else { pos };

        data.splice(insert_pos..insert_pos, paste_bytes.iter().cloned());

        // Курсор ставим на первый вставленный байт
        *cursor_pos = insert_pos;

        logger_guard.add_user_log(
            &format!(
                "Вставлено {} байт вправо от курсора (позиция {})",
                paste_bytes.len(),
                insert_pos
            ),
            3,
        );
    }

    Ok(())
}

fn parse_paste_text(text: &str) -> Vec<u8> {
    let trimmed = text.trim();
    let is_hex = trimmed
        .chars()
        .all(|c| c.is_ascii_hexdigit() || c.is_whitespace());
    if is_hex {
        trimmed
            .split_whitespace()
            .filter_map(|s| u8::from_str_radix(s, 16).ok())
            .collect()
    } else {
        trimmed.bytes().collect()
    }
}
