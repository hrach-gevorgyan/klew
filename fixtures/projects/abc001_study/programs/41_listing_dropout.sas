/*---------------------------------------------------------------------------
  41_listing_dropout.sas — Listing 16.2.1, subjects who discontinued.

  Produces : l_16_2_1_disc.rtf
  Reads    : adam.addisc, adam.adcm
  Spec     : SAP section 11, shell 16.2.1

  Concomitant medications are joined in because the reviewer's first question
  about a withdrawal for an adverse event is what the subject was taking at
  the time. Only medications open on the discontinuation date are shown; the
  full history is in Listing 16.2.4.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.addisc);

data work.disc;
   set adam.addisc;
   where CMPLFL ne "Y" and not missing(DCSREAS);
run;

proc sql;
   create table work.disc_cm as
      select d.USUBJID, d.TRT01P, d.DCSREAS, d.ADT as DISCDT,
             c.CMDECOD, c.ASTDT as CMSTDT
        from work.disc as d
             left join adam.adcm as c
               on  d.USUBJID = c.USUBJID
               and c.ASTDT  <= d.ADT
               and (c.AENDT >= d.ADT or missing(c.AENDT))
       order by d.USUBJID, c.CMDECOD;
quit;

%export_listing(ds=work.disc_cm,
                file=l_16_2_1_disc,
                title2=%str(Subjects Who Discontinued Study Treatment),
                by=USUBJID);
