-- The PDF parser of each revision (tech design 0161). Each value names what
-- the tenant gets, not the engine: accurate (MuPDF), fast (PDFium) and
-- robust (Apache PDFBox). No value at the start of an upload gives accurate.
-- strata_owner applies this file (`strata migrate`).

alter table revisions add column pdf_parser text not null default 'accurate'
check (pdf_parser in ('accurate', 'fast', 'robust'));

-- ParserNotEnabled: the worker does not enable the pdf_parser of the
-- revision (0161).
alter table revisions drop constraint revisions_error_class_check;
alter table revisions add constraint revisions_error_class_check
check (
    error_class in (
        'FileTooLarge',
        'ExtractionTimeout',
        'ExtractionMemory',
        'ExtractionCrash',
        'ExtractionOutputTooLarge',
        'ArchiveTooLarge',
        'UnsupportedFormat',
        'EncryptedFile',
        'MalformedFile',
        'InvalidOutput',
        'ParserNotEnabled'
    )
);
