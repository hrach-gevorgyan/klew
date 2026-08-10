/*****************************************************************************/
/* run_sdtm.sas - Batch driver for the SDTM layer.                         */
/* SDTM.DM first - EX, AE and SE all read it back for ARM or RFSTDTC.      */
/* Everything else here only reads RAW, so the rest of the order is        */
/* alphabetical rather than dependency-driven.                             */
/*****************************************************************************/

%include "pgm/macros/m_assert_exists.sas";

%include "pgm/sdtm/dm.sas";
%m_assert_exists(data=sdtm.dm, minobs=1);
%include "pgm/sdtm/suppdm.sas";

%include "pgm/sdtm/se.sas";
%include "pgm/sdtm/ex.sas";
%include "pgm/sdtm/ae.sas";
%include "pgm/sdtm/suppae.sas";

%include "pgm/sdtm/cm.sas";
%include "pgm/sdtm/ds.sas";
%include "pgm/sdtm/eg.sas";
%include "pgm/sdtm/lb.sas";
%include "pgm/sdtm/mh.sas";
%include "pgm/sdtm/rs.sas";
%include "pgm/sdtm/sc.sas";
%include "pgm/sdtm/sv.sas";
%include "pgm/sdtm/vs.sas";
%include "pgm/sdtm/ta.sas";
%include "pgm/sdtm/te.sas";
%include "pgm/sdtm/ti.sas";
%include "pgm/sdtm/tr.sas";
%include "pgm/sdtm/ts.sas";
%include "pgm/sdtm/tu.sas";
%include "pgm/sdtm/tv.sas";
%include "pgm/sdtm/relrec.sas";
