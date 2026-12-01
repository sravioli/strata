-- The location kind section of DOCX and CSV (tech design 0102): a part of a
-- file that starts at a heading, or the whole file. strata_owner applies this
-- file (`strata migrate`). The grants do not change.

alter table text_parts drop constraint text_parts_location_kind_check;
alter table text_parts add constraint text_parts_location_kind_check
check (location_kind in ('page', 'section', 'sheet', 'slide'));
