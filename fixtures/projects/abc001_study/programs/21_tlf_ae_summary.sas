/*---------------------------------------------------------------------------
  21_tlf_ae_summary.sas - Table 14.3.1, treatment-emergent adverse events by
  system organ class and preferred term.

  Produces : t_14_3_1_ae.rtf
  Reads    : adam.adae, adam.adsl
  Spec     : SAP section 10.2, shell 14.3.1

  STATUS: not executed in SAS. Hand-written for Klew's fixture corpus and
  validated by reading only.
  ---------------------------------------------------------------------------*/

%include "config/study_setup.sas";
%include "config/study_formats.sas";
%include "macros/m_core.sas";
%include "macros/m_stats.sas";
%include "macros/m_report.sas";

%assert_exists(ds=adam.adae);

%bigN(ds=adam.adsl, where=%str(SAFFL = "Y"), trtvar=TRT01PN, out=work.bign);

data work.teae;
   set adam.adae;
   where SAFFL = "Y" and TRTEMFL = "Y";
run;

/*---------------------------------------------------------------------------
  Overall row: subjects with at least one treatment-emergent event.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.overall as
      select TRT01PN, count(distinct USUBJID) as COUNT
        from work.teae
       group by TRT01PN;
quit;

data work.overall_row;
   merge work.overall work.bign(rename=(N=BIGN));
   by TRT01PN;
   length SOC $100 PT $100 VALUE $24;
   SOC   = "Subjects with at least one TEAE";
   PT    = "";
   SOCORD = 0;
   PTORD  = 0;
   %npct(n=COUNT, big=BIGN, out=VALUE);
   keep TRT01PN SOC PT SOCORD PTORD VALUE COUNT;
run;

/*---------------------------------------------------------------------------
  By SOC. AOCCSFL marks one record per subject per SOC, so counting rows with
  that flag counts subjects, not events.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.soc_counts as
      select TRT01PN, AEBODSYS, SOCORD, count(*) as COUNT
        from work.teae
       where AOCCSFL = "Y"
       group by TRT01PN, AEBODSYS, SOCORD;
quit;

data work.soc_rows;
   merge work.soc_counts(in=a) work.bign(rename=(N=BIGN));
   by TRT01PN;
   if a;
   length SOC $100 PT $100 VALUE $24;
   SOC   = AEBODSYS;
   PT    = "";
   PTORD = 0;
   %npct(n=COUNT, big=BIGN, out=VALUE);
   keep TRT01PN SOC PT SOCORD PTORD VALUE COUNT;
run;

/*---------------------------------------------------------------------------
  By preferred term within SOC, using AOCCPFL for the same reason.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.pt_counts as
      select TRT01PN, AEBODSYS, SOCORD, AEDECOD, count(*) as COUNT
        from work.teae
       where AOCCPFL = "Y"
       group by TRT01PN, AEBODSYS, SOCORD, AEDECOD;
quit;

/* Preferred terms are ordered by descending frequency in the highest dose
   group, per the shell, not alphabetically. */
proc sql;
   create table work.pt_order as
      select AEDECOD, sum(case when TRT01PN = 3 then COUNT else 0 end) as FREQ
        from work.pt_counts
       group by AEDECOD
       order by FREQ desc, AEDECOD;
quit;

data work.pt_order;
   set work.pt_order;
   PTORD = _n_;
run;

proc sql;
   create table work.pt_rows as
      select a.TRT01PN, a.AEBODSYS as SOC, a.AEDECOD as PT,
             a.SOCORD, b.PTORD, a.COUNT, c.N as BIGN
        from work.pt_counts as a
        left join work.pt_order as b on a.AEDECOD = b.AEDECOD
        left join work.bign     as c on a.TRT01PN = c.TRT01PN;
quit;

data work.pt_display;
   set work.pt_rows;
   length VALUE $24;
   %npct(n=COUNT, big=BIGN, out=VALUE);
   keep TRT01PN SOC PT SOCORD PTORD VALUE COUNT;
run;

/*---------------------------------------------------------------------------
  Frequency threshold: the shell shows preferred terms reported by at least
  5% of subjects in any group. Terms below that are pooled into a footnote
  count rather than dropped without trace.
  ---------------------------------------------------------------------------*/

proc sql;
   create table work.pt_keep as
      select distinct PT
        from work.pt_display as a
        left join work.bign as b on a.TRT01PN = b.TRT01PN
       where b.N > 0 and 100 * a.COUNT / b.N >= 5;
quit;

proc sql noprint;
   select count(distinct PT) into :n_below trimmed
     from work.pt_display
    where PT not in (select PT from work.pt_keep);
quit;

data work.pt_shown;
   set work.pt_display;
   if PT in (select PT from work.pt_keep);
run;

/*---------------------------------------------------------------------------
  Assemble.
  ---------------------------------------------------------------------------*/

data work.ae_all;
   set work.overall_row work.soc_rows work.pt_shown;
run;

proc sort data=work.ae_all;
   by SOCORD PTORD SOC PT TRT01PN;
run;

proc transpose data=work.ae_all out=work.ae_wide(drop=_name_) prefix=COL;
   by SOCORD PTORD SOC PT;
   id TRT01PN;
   var VALUE;
run;

data work.t_ae;
   set work.ae_wide;
   length DISPLAY $120;
   if PTORD = 0 then DISPLAY = SOC;
   else DISPLAY = cats("   ", PT);
   keep DISPLAY COL1 COL2 COL3;
run;

%export_table(ds=work.t_ae,
              file=t_14_3_1_ae,
              title2=Table 14.3.1,
              title3=Treatment-Emergent Adverse Events by System Organ Class and Preferred Term,
              pop=Safety Population);

%put NOTE: &n_below preferred term(s) below the 5%% threshold were pooled.;
