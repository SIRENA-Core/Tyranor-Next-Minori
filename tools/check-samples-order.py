#!/usr/bin/env python3
"""检查 README「已验证样本」是否按原版发售日排列（按年分组，年份和组内日期升序），
且每张表格都包含非空的「版本」列。

用法：python tools/check-samples-order.py [README 路径]
"""
import datetime
import pathlib
import re
import sys

SECTION = "## 已验证样本"
DATE_COLUMN = "发售日"
VERSION_COLUMN = "版本"
EMPTY_VERSION_PLACEHOLDERS = {
    "",
    "-",
    "--",
    "—",
    "–",
    "无",
    "n/a",
    "tbd",
    "todo",
}


def cells(line):
    return [c.strip() for c in re.split(r"(?<!\\)\|", line.strip())[1:-1]]


def check(text):
    errors = []
    lines = text.splitlines()
    if SECTION not in lines:
        return [f"找不到章节「{SECTION}」"], 0

    year = previous_year = previous_date = date_col = version_col = None
    group_rows = total = 0
    group_line = 0

    def close_group():
        if year is not None and group_rows == 0:
            errors.append(f"第 {group_line} 行：{year} 年分组下没有作品")

    start = lines.index(SECTION) + 1
    for number, line in enumerate(lines[start:], start + 1):
        if re.match(r"#{1,2} ", line):
            break
        if line.startswith("###"):
            close_group()
            match = re.fullmatch(r"### (\d{4}) 年", line.rstrip())
            if not match:
                errors.append(f"第 {number} 行：分组标题应写成「### 2015 年」")
                year = date_col = version_col = None
                continue
            year, group_line, group_rows = int(match[1]), number, 0
            previous_date = date_col = version_col = None
            if previous_year is not None and year <= previous_year:
                errors.append(f"第 {number} 行：{year} 年应排在 {previous_year} 年之前，同一年只能有一个分组")
            previous_year = year
        elif line.lstrip().startswith("|"):
            row = cells(line)
            if DATE_COLUMN in row:
                date_col = row.index(DATE_COLUMN)
                if VERSION_COLUMN in row:
                    version_col = row.index(VERSION_COLUMN)
                else:
                    version_col = None
                    errors.append(f"第 {number} 行：表头缺少「{VERSION_COLUMN}」列")
                continue
            if row and all(re.fullmatch(r":?-+:?", c) for c in row):
                continue
            total += 1
            group_rows += 1
            if year is None or date_col is None:
                errors.append(f"第 {number} 行：作品要放在年份分组里带「{DATE_COLUMN}」列的表格中")
                continue
            if version_col is not None:
                version_value = row[version_col] if version_col < len(row) else ""
                if version_value.strip().lower() in EMPTY_VERSION_PLACEHOLDERS:
                    errors.append(f"第 {number} 行：「{VERSION_COLUMN}」列不能为空或占位符（当前为「{version_value}」）")
            value = row[date_col] if date_col < len(row) else ""
            try:
                if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", value):
                    raise ValueError
                date = datetime.date.fromisoformat(value)
            except ValueError:
                errors.append(f"第 {number} 行：发售日「{value}」不是有效的 YYYY-MM-DD")
                continue
            if date.year != year:
                errors.append(f"第 {number} 行：{value} 不属于 {year} 年分组")
                continue
            if previous_date is not None and date < previous_date:
                errors.append(f"第 {number} 行：{value} 应排在 {previous_date} 之前")
            previous_date = date
    close_group()
    if total == 0:
        errors.append("样本表是空的")
    return errors, total


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    default = pathlib.Path(__file__).resolve().parent.parent / "README.md"
    path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else default
    errors, total = check(path.read_text(encoding="utf-8"))
    for error in errors:
        print(error)
    if errors:
        return 1
    print(f"已验证样本排序与版本列正确，共 {total} 项")
    return 0


if __name__ == "__main__":
    sys.exit(main())
