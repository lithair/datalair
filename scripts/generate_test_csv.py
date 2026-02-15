#!/usr/bin/env python3
"""Generate a large CSV file (~100MB) for Datalair performance testing."""

import csv
import io
import os
import random
import string
import sys
import time

OUTPUT_DIR = os.path.join(os.path.dirname(__file__), "..", "data")
OUTPUT_FILE = os.path.join(OUTPUT_DIR, "large_test.csv")
TARGET_SIZE_MB = 100

DEPARTMENTS = [
    "Engineering", "Marketing", "Sales", "HR", "Finance",
    "Operations", "Legal", "Support", "Product", "Design",
    "Data Science", "DevOps", "QA", "Security", "Research",
]

CITIES = [
    "Paris", "Lyon", "Marseille", "Toulouse", "Bordeaux",
    "Lille", "Nice", "Nantes", "Strasbourg", "Montpellier",
    "Rennes", "Grenoble", "Rouen", "Toulon", "Clermont-Ferrand",
]

STATUSES = ["Active", "Inactive", "On Leave", "Contractor", "Probation"]

FIRST_NAMES = [
    "Alice", "Bob", "Claire", "David", "Eva", "Frank", "Grace", "Hugo",
    "Isabelle", "Jean", "Karen", "Louis", "Marie", "Nicolas", "Olivia",
    "Pierre", "Quentin", "Rachel", "Sophie", "Thomas", "Ursula", "Victor",
    "Wendy", "Xavier", "Yves", "Zoe", "Antoine", "Brigitte", "Camille",
    "Damien", "Elise", "Fabien", "Gabrielle", "Henri", "Ines", "Jules",
]

LAST_NAMES = [
    "Martin", "Bernard", "Dubois", "Thomas", "Robert", "Richard",
    "Petit", "Durand", "Leroy", "Moreau", "Simon", "Laurent",
    "Lefebvre", "Michel", "Garcia", "David", "Bertrand", "Roux",
    "Vincent", "Fournier", "Morel", "Girard", "Andre", "Mercier",
    "Dupont", "Lambert", "Bonnet", "Francois", "Martinez", "Legrand",
]

PROJECTS = [
    "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta",
    "Theta", "Iota", "Kappa", "Lambda", "Mu", "Nu", "Xi", "Omicron",
    "Phoenix", "Aurora", "Nebula", "Titan", "Orion",
]


def random_email(first: str, last: str, idx: int) -> str:
    domains = ["example.com", "corp.net", "work.org", "company.fr"]
    return f"{first.lower()}.{last.lower()}{idx}@{random.choice(domains)}"


def random_note() -> str:
    words = random.randint(5, 25)
    return " ".join(
        "".join(random.choices(string.ascii_lowercase, k=random.randint(3, 10)))
        for _ in range(words)
    )


def main() -> None:
    target_bytes = TARGET_SIZE_MB * 1024 * 1024
    os.makedirs(OUTPUT_DIR, exist_ok=True)

    print(f"Generating ~{TARGET_SIZE_MB}MB CSV -> {OUTPUT_FILE}")
    start = time.time()

    with open(OUTPUT_FILE, "w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow([
            "id", "first_name", "last_name", "email", "department",
            "city", "salary", "age", "status", "project",
            "hire_year", "rating", "notes",
        ])

        row_count = 0
        written = 0

        while written < target_bytes:
            row_count += 1
            first = random.choice(FIRST_NAMES)
            last = random.choice(LAST_NAMES)
            row = [
                row_count,
                first,
                last,
                random_email(first, last, row_count),
                random.choice(DEPARTMENTS),
                random.choice(CITIES),
                round(random.uniform(30000, 150000), 2),
                random.randint(22, 65),
                random.choice(STATUSES),
                random.choice(PROJECTS),
                random.randint(2000, 2025),
                round(random.uniform(1.0, 5.0), 1),
                random_note(),
            ]
            writer.writerow(row)

            # Check size every 10000 rows to avoid constant stat calls
            if row_count % 10000 == 0:
                f.flush()
                written = f.tell()
                pct = min(100, written * 100 // target_bytes)
                print(f"\r  {row_count:,} rows — {written // (1024*1024)}MB / {TARGET_SIZE_MB}MB ({pct}%)", end="")

    elapsed = time.time() - start
    final_size = os.path.getsize(OUTPUT_FILE)
    print(f"\r  {row_count:,} rows — {final_size // (1024*1024)}MB — done in {elapsed:.1f}s")
    print(f"Output: {os.path.abspath(OUTPUT_FILE)}")


if __name__ == "__main__":
    main()
